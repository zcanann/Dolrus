use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_common_effect_graph::{
    EffectGraphBulkMemoryPlanFootprints, EffectGraphBulkMemoryPlanKind, EffectGraphMemoryEffectLayout, EffectGraphPreparedEffectGroupMemberPayloadRef,
};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_bulk_memory_plan_execution::{
    GbaMachineArm7tdmiBulkMemoryPlanExecutionResult, GbaMachineArm7tdmiPreparedBulkCopyExecution, GbaMachineArm7tdmiPreparedBulkCopyRunContract,
    GbaMachineArm7tdmiPreparedBulkFillExecution, GbaMachineArm7tdmiPreparedBulkFillRunContract,
};
use super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult;
use super::arm7tdmi_instruction_addressing::{
    advance_program_counter_for_sequential_execution, static_instruction_address_for_op, static_instruction_fetch_timing_plan,
};
use super::arm7tdmi_prepared_effect_group_payload::GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload;
use super::arm7tdmi_prepared_effect_group_serial_build_plan::GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan;
use super::arm7tdmi_prepared_effect_group_serial_executor::GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, direct_safe_load_materialized_instruction_timing_outcome, direct_safe_store_materialized_instruction_timing_outcome,
};
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiBlockFallbackReason;

impl GbaMachine {
    pub(in crate::gba_machine) fn try_execute_prepared_static_table_init_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled() || max_cycle_count == 0 {
            return Ok(None);
        }
        if memory_effect_layout.source_base_register_index().is_some()
            || memory_effect_layout.data_register_index().is_some()
            || memory_effect_layout.ordered_data_register_slots() == 0
            || memory_effect_layout.transfer_count() != u32::from(prepared_block_memory_op_count)
        {
            return Ok(None);
        }
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return Ok(None);
        };
        if destination_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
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

        let destination_base_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(destination_base_register_index))?;
        let destination_start_address = destination_base_address.wrapping_add(memory_effect_layout.destination_start_offset());
        if destination_start_address != access_width.aligned_address(destination_start_address) {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;
        let access_byte_width = access_width.byte_count();

        for transfer_index in 0..memory_effect_layout.transfer_count() {
            let Some(data_register_index) = memory_effect_layout.ordered_data_register_index(transfer_index) else {
                return Ok(None);
            };
            if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
                return Ok(None);
            }
            let data_address = destination_start_address
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static table-init data address overflowed during proof"))?;
            if data_address != access_width.aligned_address(data_address)
                || self
                    .memory_map
                    .direct_safe_store_surface(data_address, access_width)
                    .is_none()
            {
                return Ok(None);
            }
            let instruction_address = static_instruction_address_for_op(instruction_address, execution_mode, transfer_index)?;
            let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
            let timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                data_address,
                access_width,
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared static table-init instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static table-init run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(instruction_address);
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };

        for transfer_index in 0..memory_effect_layout.transfer_count() {
            let data_address = destination_start_address
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static table-init data address overflowed during execution"))?;
            let store_surface = self
                .memory_map
                .direct_safe_store_surface(data_address, access_width)
                .ok_or_else(|| DolrusError::new("gba machine prepared static table-init store surface was no longer available"))?;
            let data_register_index = memory_effect_layout
                .ordered_data_register_index(transfer_index)
                .ok_or_else(|| DolrusError::new("gba machine prepared static table-init register slot disappeared during execution"))?;
            let stored_value = self
                .arm7tdmi_register_file
                .read_register(usize::from(data_register_index))?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(data_address, access_width);
            self.memory_map
                .store_direct_safe_value(store_surface, access_width, stored_value)?;
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, execution_mode, last_instruction_address);

        let actual_exit_address = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared static table-init exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        let executed_instruction_count = memory_effect_layout.transfer_count();
        let transfer_byte_count = u64::from(executed_instruction_count).saturating_mul(u64::from(access_byte_width));
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_table_init_execution(transfer_byte_count);
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_bulk_memory_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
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

        let bulk_memory_plan = self.static_arm7tdmi_bulk_memory_plan_for_execution_address(instruction_address, execution_mode);
        if bulk_memory_plan.is_noop() {
            return Ok(None);
        }
        let prepared_op_count = u32::from(prepared_block_memory_op_count);
        match bulk_memory_plan.kind() {
            EffectGraphBulkMemoryPlanKind::Fill if prepared_op_count != bulk_memory_plan.transfer_count() => return Ok(None),
            EffectGraphBulkMemoryPlanKind::Copy if prepared_op_count != bulk_memory_plan.transfer_count().saturating_mul(2) => return Ok(None),
            EffectGraphBulkMemoryPlanKind::Noop => return Ok(None),
            _ => {}
        }
        let guard_snapshot = match self.guard_active_tail_bulk_memory_plan(bulk_memory_plan) {
            GbaMachineArm7tdmiBulkMemoryPlanGuardResult::NoPlan | GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Fail(_) => return Ok(None),
            GbaMachineArm7tdmiBulkMemoryPlanGuardResult::Pass(guard_snapshot) => guard_snapshot,
        };

        match self.try_execute_guarded_active_tail_bulk_memory_plan(bulk_memory_plan, guard_snapshot) {
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedFill(prepared_fill) => {
                if u32::from(prepared_block_memory_op_count) != prepared_fill.transfer_count() {
                    return Ok(None);
                }
                self.try_execute_prepared_static_bulk_fill_execution(
                    instruction_address,
                    execution_mode,
                    max_cycle_count,
                    prepared_fill,
                    static_exit_program_counter,
                )
            }
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedCopy(prepared_copy) => {
                if u32::from(prepared_block_memory_op_count) != prepared_copy.transfer_count().saturating_mul(2) {
                    return Ok(None);
                }
                self.try_execute_prepared_static_bulk_copy_execution(
                    instruction_address,
                    execution_mode,
                    max_cycle_count,
                    prepared_copy,
                    static_exit_program_counter,
                )
            }
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::Fallback => Ok(None),
        }
    }

    fn try_execute_prepared_static_bulk_fill_execution(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let executed_instruction_count = prepared_fill.transfer_count();
        if max_cycle_count == 0 || executed_instruction_count == 0 {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;
        let access_byte_width = prepared_fill.access_width().byte_count();

        for transfer_index in 0..executed_instruction_count {
            let instruction_address = static_instruction_address_for_op(instruction_address, execution_mode, transfer_index)?;
            let data_address = prepared_fill
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk fill data address overflowed during timing"))?;
            let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
            let timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                data_address,
                prepared_fill.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared static bulk fill instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk fill run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(instruction_address);
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };

        self.execute_prepared_bulk_fill_memory_commit(prepared_fill)?;
        for transfer_index in 0..executed_instruction_count {
            let data_address = prepared_fill
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk fill data address overflowed during invalidation"))?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(data_address, prepared_fill.access_width());
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, execution_mode, last_instruction_address);

        let actual_exit_address = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared static bulk fill exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_fill_execution(prepared_fill.transfer_byte_count());
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }

    fn try_execute_prepared_static_bulk_copy_execution(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_copy: GbaMachineArm7tdmiPreparedBulkCopyExecution,
        static_exit_program_counter: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let executed_instruction_count = prepared_copy.transfer_count().saturating_mul(2);
        if max_cycle_count == 0 || executed_instruction_count == 0 {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;
        let access_byte_width = prepared_copy.access_width().byte_count();

        for transfer_index in 0..prepared_copy.transfer_count() {
            let source_address = prepared_copy
                .source_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy source address overflowed during timing"))?;
            let destination_address = prepared_copy
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy destination address overflowed during timing"))?;

            let load_op_index = transfer_index.saturating_mul(2);
            let load_instruction_address = static_instruction_address_for_op(instruction_address, execution_mode, load_op_index)?;
            let load_fetch_timing_plan = static_instruction_fetch_timing_plan(load_instruction_address, execution_mode);
            let load_timing_outcome = direct_safe_load_materialized_instruction_timing_outcome(
                fetch_kind,
                load_instruction_address,
                load_fetch_timing_plan,
                load_fetch_timing_plan.access_width(),
                source_address,
                prepared_copy.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if load_timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared static bulk copy load instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(load_timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = load_timing_outcome.game_pak_prefetch_state();
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;

            let store_op_index = load_op_index
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy store op index overflowed"))?;
            let store_instruction_address = static_instruction_address_for_op(instruction_address, execution_mode, store_op_index)?;
            let store_fetch_timing_plan = static_instruction_fetch_timing_plan(store_instruction_address, execution_mode);
            let store_timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                store_instruction_address,
                store_fetch_timing_plan,
                store_fetch_timing_plan.access_width(),
                destination_address,
                prepared_copy.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if store_timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared static bulk copy store instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(store_timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = store_timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(store_instruction_address);
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };
        let final_source_address = prepared_copy
            .source_start_address()
            .checked_add(
                prepared_copy
                    .transfer_count()
                    .saturating_sub(1)
                    .saturating_mul(access_byte_width),
            )
            .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy final source address overflowed"))?;
        let final_data_value = self
            .memory_map
            .load(final_source_address, prepared_copy.access_width())?;

        self.execute_prepared_bulk_copy_memory_commit(prepared_copy)?;
        for transfer_index in 0..prepared_copy.transfer_count() {
            let destination_address = prepared_copy
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy destination address overflowed during invalidation"))?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(destination_address, prepared_copy.access_width());
        }
        self.arm7tdmi_register_file
            .write_register(usize::from(prepared_copy.data_register_index()), final_data_value)?;
        for _ in 0..executed_instruction_count {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, execution_mode, last_instruction_address);

        let actual_exit_address = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared static bulk copy exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_copy_execution(prepared_copy.transfer_byte_count());
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            None,
        )))
    }

    fn execute_prepared_bulk_active_tail_serial_memory_commit(
        &mut self,
        member_payload_ref: EffectGraphPreparedEffectGroupMemberPayloadRef,
        executable_payload: GbaMachineArm7tdmiPreparedEffectGroupExecutablePayload,
        footprints: EffectGraphBulkMemoryPlanFootprints,
    ) -> Result<(), DolrusError> {
        self.arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_serial_bulk_memory_commit_attempt();
        let mut serial_build_plan = GbaMachineArm7tdmiPreparedEffectGroupSerialBuildPlan::default();
        let append_outcome = serial_build_plan.append_serial_member(member_payload_ref, executable_payload, &footprints.footprints());
        if append_outcome.is_rejected() {
            return Err(DolrusError::new(format!(
                "gba machine prepared bulk active-tail serial commit rejected its single member group: {:?}",
                append_outcome.kind()
            )));
        }
        let serial_bulk_execution_plan = GbaMachineArm7tdmiPreparedEffectGroupSerialExecutor::try_build_bulk_execution_plan(serial_build_plan.serial_handoff())
            .ok_or_else(|| DolrusError::new("gba machine prepared bulk active-tail serial commit failed to build a bulk execution plan"))?;
        let execution_outcome = self.execute_prepared_effect_group_serial_bulk_memory_plan(serial_bulk_execution_plan, true)?;
        if execution_outcome.is_rejected() {
            self.arm7tdmi_performance_counters
                .record_runtime_safe_active_block_tail_serial_bulk_memory_commit_reject(execution_outcome.reject_reason());
            return Err(DolrusError::new(format!(
                "gba machine prepared bulk active-tail serial commit rejected execution: {:?}",
                execution_outcome.reject_reason()
            )));
        }
        self.arm7tdmi_performance_counters
            .record_runtime_safe_active_block_tail_serial_bulk_memory_commit_completed();

        Ok(())
    }

    pub(super) fn try_execute_prepared_bulk_fill_active_block_tail_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedBulkFillRunContract,
        max_cycle_count: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if max_cycle_count == 0 || self.execution_diagnostics_enabled() {
            return Ok(None);
        }

        let first_tail_cursor = run_contract.first_tail_cursor();
        if !self.direct_safe_active_tail_cursor_matches_current_execution(first_tail_cursor)? {
            self.clear_active_arm7tdmi_block_cursor();
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMismatch);
            return Ok(None);
        }

        let prepared_fill = run_contract.prepared_fill();
        let consumed_op_count = run_contract.consumed_op_count();
        let executed_instruction_count = u32::from(consumed_op_count);
        if executed_instruction_count == 0 {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;
        let access_byte_width = prepared_fill.access_width().byte_count();

        for transfer_index in 0..consumed_op_count {
            let Some(tail_cursor) = self
                .trusted_active_arm7tdmi_block_tail_cursor_after_op_count(first_tail_cursor, transfer_index)
                .and_then(|cursor| cursor)
            else {
                return Ok(None);
            };
            let transfer_index = u32::from(transfer_index);
            let data_address = prepared_fill
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk fill data address overflowed during timing"))?;
            let instruction_fetch_timing_plan = tail_cursor.instruction_fetch_timing_plan;
            let timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                tail_cursor.instruction_address(),
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                data_address,
                prepared_fill.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared bulk fill instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk fill run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(tail_cursor.instruction_address());
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };

        let serial_commit_invalidated_destination_range = if prepared_fill.vector_lane_plan().is_noop() {
            self.execute_prepared_bulk_active_tail_serial_memory_commit(
                EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(u64::from(first_tail_cursor.instruction_address()), consumed_op_count),
                prepared_fill.lowered_effect_group_payload(first_tail_cursor.instruction_address()),
                prepared_fill.footprints(),
            )?;
            true
        } else {
            self.execute_prepared_bulk_fill_memory_commit(prepared_fill)?;
            false
        };
        for transfer_index in 0..executed_instruction_count {
            let data_address = prepared_fill
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk fill data address overflowed during invalidation"))?;
            if !serial_commit_invalidated_destination_range {
                self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(data_address, prepared_fill.access_width());
            }
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, first_tail_cursor.execution_mode())?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, first_tail_cursor.execution_mode(), last_instruction_address);

        let executed_instruction_count_usize = usize::try_from(executed_instruction_count)
            .map_err(|_| DolrusError::new("gba machine prepared bulk fill executed instruction count exceeded host usize"))?;
        let Some(next_tail_cursor) = self.advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(first_tail_cursor, executed_instruction_count_usize)
        else {
            return Err(DolrusError::new(
                "gba machine prepared bulk fill could not advance active cursor after execution",
            ));
        };
        let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
            next_tail_cursor
        } else {
            None
        };

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_fill_execution(prepared_fill.transfer_byte_count());
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            next_tail_cursor,
        )))
    }

    pub(super) fn try_execute_prepared_bulk_copy_active_block_tail_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedBulkCopyRunContract,
        max_cycle_count: u32,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if max_cycle_count == 0 || self.execution_diagnostics_enabled() {
            return Ok(None);
        }

        let first_tail_cursor = run_contract.first_tail_cursor();
        if !self.direct_safe_active_tail_cursor_matches_current_execution(first_tail_cursor)? {
            self.clear_active_arm7tdmi_block_cursor();
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMismatch);
            return Ok(None);
        }

        let prepared_copy = run_contract.prepared_copy();
        let consumed_op_count = run_contract.consumed_op_count();
        let executed_instruction_count = u32::from(consumed_op_count);
        if executed_instruction_count == 0 {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let mut fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = None;
        let access_byte_width = prepared_copy.access_width().byte_count();

        for transfer_index in 0..prepared_copy.transfer_count() {
            let load_op_offset =
                u16::try_from(transfer_index.saturating_mul(2)).map_err(|_| DolrusError::new("gba machine prepared bulk copy load op offset exceeded u16"))?;
            let store_op_offset = load_op_offset
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy store op offset overflowed"))?;
            let Some(load_tail_cursor) = self
                .trusted_active_arm7tdmi_block_tail_cursor_after_op_count(first_tail_cursor, load_op_offset)
                .and_then(|cursor| cursor)
            else {
                return Ok(None);
            };
            let Some(store_tail_cursor) = self
                .trusted_active_arm7tdmi_block_tail_cursor_after_op_count(first_tail_cursor, store_op_offset)
                .and_then(|cursor| cursor)
            else {
                return Ok(None);
            };
            let source_address = prepared_copy
                .source_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy source address overflowed during timing"))?;
            let destination_address = prepared_copy
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy destination address overflowed during timing"))?;

            let load_fetch_timing_plan = load_tail_cursor.instruction_fetch_timing_plan;
            let load_timing_outcome = direct_safe_load_materialized_instruction_timing_outcome(
                fetch_kind,
                load_tail_cursor.instruction_address(),
                load_fetch_timing_plan,
                load_fetch_timing_plan.access_width(),
                source_address,
                prepared_copy.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if load_timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared bulk copy load instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(load_timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = load_timing_outcome.game_pak_prefetch_state();
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;

            let store_fetch_timing_plan = store_tail_cursor.instruction_fetch_timing_plan;
            let store_timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                store_tail_cursor.instruction_address(),
                store_fetch_timing_plan,
                store_fetch_timing_plan.access_width(),
                destination_address,
                prepared_copy.access_width(),
                game_pak_prefetch_state,
                timing_surface,
            )?;
            if store_timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared bulk copy store instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(store_timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy run cycle count overflowed"))?;
            if total_cycle_count > max_cycle_count {
                return Ok(None);
            }
            game_pak_prefetch_state = store_timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(store_tail_cursor.instruction_address());
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };
        let final_source_address = prepared_copy
            .source_start_address()
            .checked_add(
                prepared_copy
                    .transfer_count()
                    .saturating_sub(1)
                    .saturating_mul(access_byte_width),
            )
            .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy final source address overflowed"))?;
        let final_data_value = self
            .memory_map
            .load(final_source_address, prepared_copy.access_width())?;

        let serial_commit_invalidated_destination_range = if prepared_copy.vector_lane_plan().is_noop() {
            self.execute_prepared_bulk_active_tail_serial_memory_commit(
                EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(u64::from(first_tail_cursor.instruction_address()), consumed_op_count),
                prepared_copy.lowered_effect_group_payload(first_tail_cursor.instruction_address()),
                prepared_copy.footprints(),
            )?;
            true
        } else {
            self.execute_prepared_bulk_copy_memory_commit(prepared_copy)?;
            false
        };
        for transfer_index in 0..prepared_copy.transfer_count() {
            let destination_address = prepared_copy
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk copy destination address overflowed during invalidation"))?;
            if !serial_commit_invalidated_destination_range {
                self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(destination_address, prepared_copy.access_width());
            }
        }
        self.arm7tdmi_register_file
            .write_register(usize::from(prepared_copy.data_register_index()), final_data_value)?;
        for _ in 0..executed_instruction_count {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, first_tail_cursor.execution_mode())?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, first_tail_cursor.execution_mode(), last_instruction_address);

        let executed_instruction_count_usize = usize::try_from(executed_instruction_count)
            .map_err(|_| DolrusError::new("gba machine prepared bulk copy executed instruction count exceeded host usize"))?;
        let Some(next_tail_cursor) = self.advance_active_arm7tdmi_block_tail_cursor_after_trusted_run(first_tail_cursor, executed_instruction_count_usize)
        else {
            return Err(DolrusError::new(
                "gba machine prepared bulk copy could not advance active cursor after execution",
            ));
        };
        let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
            next_tail_cursor
        } else {
            None
        };

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_copy_execution(prepared_copy.transfer_byte_count());
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            next_tail_cursor,
        )))
    }
}
