use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_common_effect_graph::EffectGraphMemoryEffectLayout;
use emulation_gba_memory::GbaMemoryMapDirectSafeLoadSurface;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_decode_cache::CachedDecodedInstruction;
use super::arm7tdmi_effect_block::{GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload, GbaMachineArm7tdmiPreparedRegisterEffectOp};
use super::arm7tdmi_instruction_addressing::{
    advance_program_counter_for_sequential_execution, static_instruction_address_for_op, static_instruction_fetch_timing_plan,
};
use super::arm7tdmi_prepared_effect_instruction_filter::prepared_static_block_memory_decoded_instruction_is_supported;
use super::arm7tdmi_standard_execution_source::GbaMachineArm7tdmiStandardExecutionSource;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionFetchTimingPlan,
    direct_safe_load_materialized_instruction_timing_outcome, direct_safe_store_materialized_instruction_timing_outcome,
    register_only_materialized_instruction_timing_outcome,
};
use crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionStep;

const fn prepared_direct_memory_load_surface_is_runtime_quiet(load_surface: GbaMemoryMapDirectSafeLoadSurface) -> bool {
    !matches!(
        load_surface,
        GbaMemoryMapDirectSafeLoadSurface::IoByte { .. }
            | GbaMemoryMapDirectSafeLoadSurface::IoDispstatHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoDmaHalfword { .. }
            | GbaMemoryMapDirectSafeLoadSurface::IoDmaWord { .. }
            | GbaMemoryMapDirectSafeLoadSurface::IoIeHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoIfHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoImeHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoKeyinputHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoVcountHalfword
            | GbaMemoryMapDirectSafeLoadSurface::IoWaitcntHalfword
    )
}

impl GbaMachine {
    pub(in crate::gba_machine) fn try_execute_prepared_static_direct_memory_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        _max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            return Ok(None);
        }
        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }

        let mut total_cycle_count = 0u32;
        let mut executed_instruction_count = 0u32;
        for op_index in 0..prepared_block_memory_op_count {
            let expected_instruction_address = static_instruction_address_for_op(instruction_address, execution_mode, u32::from(op_index))?;
            let standard_execution_source = GbaMachineArm7tdmiStandardExecutionSource::new(expected_instruction_address, execution_mode);
            let Some(cached_decoded_instruction) = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)?
            else {
                break;
            };
            if !prepared_static_block_memory_decoded_instruction_is_supported(cached_decoded_instruction) {
                break;
            }

            let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(expected_instruction_address, execution_mode);
            let Some(instruction_step) = self.try_execute_prepared_static_direct_memory_instruction(
                cached_decoded_instruction,
                expected_instruction_address,
                instruction_fetch_timing_plan,
                execution_mode,
            )?
            else {
                break;
            };
            if instruction_step.writes_program_counter() {
                executed_instruction_count = executed_instruction_count.saturating_add(1);
                total_cycle_count = total_cycle_count.saturating_add(instruction_step.cycle_count());
                self.arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_execution(executed_instruction_count);
                return Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
                    total_cycle_count,
                    executed_instruction_count,
                    None,
                )));
            }
            total_cycle_count = total_cycle_count
                .checked_add(instruction_step.cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static direct-memory effect block cycle count overflowed"))?;
            executed_instruction_count = executed_instruction_count.saturating_add(1);
        }

        if executed_instruction_count == 0 {
            return Ok(None);
        }
        if executed_instruction_count == u32::from(prepared_block_memory_op_count) {
            let actual_exit_address = self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            if actual_exit_address != static_exit_program_counter {
                return Err(DolrusError::new(format!(
                    "gba machine prepared static direct-memory effect block exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
                )));
            }
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }

    fn try_execute_prepared_static_direct_memory_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        if let Some(instruction_step) = self.execute_condition_failed_arm_memory_plan_from_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )? {
            self.arm7tdmi_performance_counters
                .record_direct_safe_memory_plan_instruction();
            return Ok(Some(instruction_step));
        }
        if let Some(instruction_step) = self.execute_direct_safe_arm7tdmi_memory_plan_from_standard_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )? {
            return Ok(Some(instruction_step));
        }
        if let Some(instruction_step) = self.execute_direct_safe_arm_block_transfer_from_standard_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )? {
            return Ok(Some(instruction_step));
        }
        self.execute_direct_safe_thumb_block_transfer_from_standard_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
        )
    }
}

impl GbaMachine {
    pub(in crate::gba_machine) fn try_execute_prepared_static_composed_direct_memory_layout_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || execution_mode != ArmExecutionMode::Thumb
            || max_cycle_count == 0
            || direct_memory_payload.op_count() == 0
            || direct_memory_payload.op_count() != prepared_block_memory_op_count
            || direct_memory_payload.memory_op_offset() == 0
            || direct_memory_payload.memory_op_offset().saturating_add(1) != direct_memory_payload.op_count()
            || !memory_effect_layout.is_known()
            || memory_effect_layout.is_block_effect()
            || memory_effect_layout.transfer_count() != 1
            || memory_effect_layout.is_read_effect() == memory_effect_layout.is_write_effect()
        {
            return Ok(None);
        }
        let Some(data_register_index) = memory_effect_layout.data_register_index() else {
            return Ok(None);
        };
        if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return Ok(None);
        }
        let access_width = match memory_effect_layout.access_byte_width() {
            1 => Arm7tdmiMemoryAccessWidth::Byte,
            2 => Arm7tdmiMemoryAccessWidth::Halfword,
            4 => Arm7tdmiMemoryAccessWidth::Word,
            _ => return Ok(None),
        };
        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }

        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let initial_fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut working_register_file = self.arm7tdmi_register_file.clone();
        let mut total_cycle_count = 0u32;

        let register_prefix = direct_memory_payload.register_prefix();
        for op_offset in 0..usize::from(register_prefix.op_count()) {
            let op = register_prefix.op(op_offset);
            match op {
                GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(effect) => {
                    effect.apply(&mut working_register_file)?;
                }
                GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbDataProcessing(effect) => {
                    effect.apply(&mut working_register_file)?;
                }
                GbaMachineArm7tdmiPreparedRegisterEffectOp::None => return Ok(None),
            }
            advance_program_counter_for_sequential_execution(&mut working_register_file, execution_mode)?;

            let current_instruction_address = instruction_address.wrapping_add((op_offset as u32).saturating_mul(execution_mode.instruction_width_bytes()));
            let instruction_fetch_timing_plan =
                GbaMachineArm7tdmiInstructionFetchTimingPlan::new(GbaMachineArm7tdmiAccessRegion::from_address(current_instruction_address), execution_mode);
            let timing_outcome = register_only_materialized_instruction_timing_outcome(
                if op_offset == 0 {
                    initial_fetch_kind
                } else {
                    GbaMachineArm7tdmiFetchKind::Sequential
                },
                current_instruction_address,
                instruction_fetch_timing_plan,
                game_pak_prefetch_state,
                timing_surface,
                0,
            )?;
            let instruction_cycle_count = timing_outcome.total_cycle_count();
            if instruction_cycle_count == 0 {
                return Err(DolrusError::new(
                    "gba machine prepared composed direct-memory register prefix recorded a zero-cycle instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(instruction_cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine prepared composed direct-memory cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        }

        let data_address = if memory_effect_layout.is_read_effect() {
            let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
                return Ok(None);
            };
            let source_base_address = working_register_file.read_register(usize::from(source_base_register_index))?;
            source_base_address.wrapping_add(memory_effect_layout.source_start_offset())
        } else {
            let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
                return Ok(None);
            };
            if destination_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
                return Ok(None);
            }
            let destination_base_address = working_register_file.read_register(usize::from(destination_base_register_index))?;
            destination_base_address.wrapping_add(memory_effect_layout.destination_start_offset())
        };
        if data_address != access_width.aligned_address(data_address) {
            return Ok(None);
        }

        let memory_instruction_address =
            instruction_address.wrapping_add(u32::from(direct_memory_payload.memory_op_offset()).saturating_mul(execution_mode.instruction_width_bytes()));
        let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(memory_instruction_address, execution_mode);
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        let timing_outcome = if memory_effect_layout.is_read_effect() {
            direct_safe_load_materialized_instruction_timing_outcome(
                GbaMachineArm7tdmiFetchKind::Sequential,
                memory_instruction_address,
                instruction_fetch_timing_plan,
                instruction_access_width,
                data_address,
                access_width,
                game_pak_prefetch_state,
                timing_surface,
            )?
        } else {
            direct_safe_store_materialized_instruction_timing_outcome(
                GbaMachineArm7tdmiFetchKind::Sequential,
                memory_instruction_address,
                instruction_fetch_timing_plan,
                instruction_access_width,
                data_address,
                access_width,
                game_pak_prefetch_state,
                timing_surface,
            )?
        };
        let memory_cycle_count = timing_outcome.total_cycle_count();
        if memory_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine prepared composed direct-memory recorded a zero-cycle memory instruction",
            ));
        }
        total_cycle_count = total_cycle_count
            .checked_add(memory_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine prepared composed direct-memory cycle count overflowed"))?;
        if total_cycle_count > max_cycle_count {
            return Ok(None);
        }

        let store_value = if memory_effect_layout.is_write_effect() {
            Some(working_register_file.read_register(usize::from(data_register_index))?)
        } else {
            None
        };
        advance_program_counter_for_sequential_execution(&mut working_register_file, execution_mode)?;
        let actual_exit_address = working_register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared composed direct-memory exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        if initial_fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        if memory_effect_layout.is_read_effect() {
            let Some(load_surface) = self
                .memory_map
                .direct_safe_load_surface(data_address, access_width)?
            else {
                return Ok(None);
            };
            if !prepared_direct_memory_load_surface_is_runtime_quiet(load_surface) {
                return Ok(None);
            }
            let loaded_value = self
                .memory_map
                .load_direct_safe_value(load_surface, access_width)?;
            working_register_file.write_register(usize::from(data_register_index), loaded_value)?;
        } else {
            let Some(store_surface) = self
                .memory_map
                .direct_safe_store_surface(data_address, access_width)
            else {
                return Ok(None);
            };
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(data_address, access_width);
            let Some(store_value) = store_value else {
                return Ok(None);
            };
            self.memory_map
                .store_direct_safe_value(store_surface, access_width, store_value)?;
        }

        self.arm7tdmi_register_file = working_register_file;
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, execution_mode, memory_instruction_address);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(u32::from(direct_memory_payload.op_count()));
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            u32::from(direct_memory_payload.op_count()),
            None,
        )))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_direct_memory_layout_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || execution_mode != ArmExecutionMode::Thumb
            || max_cycle_count == 0
            || prepared_block_memory_op_count != 1
            || !memory_effect_layout.is_known()
            || memory_effect_layout.is_block_effect()
            || memory_effect_layout.transfer_count() != 1
            || memory_effect_layout.is_read_effect() == memory_effect_layout.is_write_effect()
        {
            return Ok(None);
        }
        let Some(data_register_index) = memory_effect_layout.data_register_index() else {
            return Ok(None);
        };
        if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return Ok(None);
        }
        let access_width = match memory_effect_layout.access_byte_width() {
            1 => Arm7tdmiMemoryAccessWidth::Byte,
            2 => Arm7tdmiMemoryAccessWidth::Halfword,
            4 => Arm7tdmiMemoryAccessWidth::Word,
            _ => return Ok(None),
        };
        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }

        let data_address = if memory_effect_layout.is_read_effect() {
            let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
                return Ok(None);
            };
            let source_base_address = self
                .arm7tdmi_register_file
                .read_register(usize::from(source_base_register_index))?;
            source_base_address.wrapping_add(memory_effect_layout.source_start_offset())
        } else {
            let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
                return Ok(None);
            };
            if destination_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
                return Ok(None);
            }
            let destination_base_address = self
                .arm7tdmi_register_file
                .read_register(usize::from(destination_base_register_index))?;
            destination_base_address.wrapping_add(memory_effect_layout.destination_start_offset())
        };
        if data_address != access_width.aligned_address(data_address) {
            return Ok(None);
        }

        let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let timing_outcome = if memory_effect_layout.is_read_effect() {
            direct_safe_load_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_access_width,
                data_address,
                access_width,
                game_pak_prefetch_state,
                timing_surface,
            )?
        } else {
            direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_access_width,
                data_address,
                access_width,
                game_pak_prefetch_state,
                timing_surface,
            )?
        };
        if timing_outcome.total_cycle_count() == 0 || timing_outcome.total_cycle_count() > max_cycle_count {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }

        if memory_effect_layout.is_read_effect() {
            let Some(load_surface) = self
                .memory_map
                .direct_safe_load_surface(data_address, access_width)?
            else {
                return Ok(None);
            };
            if !prepared_direct_memory_load_surface_is_runtime_quiet(load_surface) {
                return Ok(None);
            }
            let loaded_value = self
                .memory_map
                .load_direct_safe_value(load_surface, access_width)?;
            self.arm7tdmi_register_file
                .write_register(usize::from(data_register_index), loaded_value)?;
        } else {
            let Some(store_surface) = self
                .memory_map
                .direct_safe_store_surface(data_address, access_width)
            else {
                return Ok(None);
            };
            let stored_value = self
                .arm7tdmi_register_file
                .read_register(usize::from(data_register_index))?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(data_address, access_width);
            self.memory_map
                .store_direct_safe_value(store_surface, access_width, stored_value)?;
        }
        advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);

        let actual_exit_address = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared direct-memory exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(1);
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(timing_outcome.total_cycle_count(), 1, None)))
    }
}
