use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiArmBlockDataTransferRegisterWalkPlan, Arm7tdmiMemoryAccessWidth, Arm7tdmiThumbBlockDataTransferRegisterWalkPlan};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_arm_interpreter::{prepare_program_counter_for_control_transfer, should_execute_arm_opcode};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_block_transfer_address::{
    checked_block_transfer_word_address, checked_thumb_block_transfer_word_address, direct_safe_arm_block_transfer_start_address,
    direct_safe_arm_block_transfer_writeback_value,
};
use super::arm7tdmi_block_transfer_load_proof_set::empty_direct_safe_arm_block_transfer_load_proofs;
use super::arm7tdmi_instruction_addressing::{advance_program_counter_for_sequential_execution, static_instruction_fetch_timing_plan};
use super::arm7tdmi_prepared_block_memory_layout::{
    prepared_arm_block_transfer_layout_matches_current_instruction, prepared_thumb_block_transfer_layout_matches_current_instruction,
};
use super::arm7tdmi_store_value::direct_safe_arm_store_value;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionCycleCounter, direct_safe_load_block_transfer_materialized_instruction_timing_outcome,
    direct_safe_store_block_transfer_materialized_instruction_timing_outcome,
};

const ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT: usize = 16;
const THUMB_BLOCK_DATA_TRANSFER_TARGET_MASK: u32 = 0xFFFF_FFFE;

impl GbaMachine {
    pub(in crate::gba_machine) fn try_execute_prepared_static_arm_block_transfer_layout_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
        memory_effect_layout: emulation_common_effect_graph::EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || execution_mode != ArmExecutionMode::Arm
            || max_cycle_count == 0
            || prepared_block_memory_op_count != 1
            || !memory_effect_layout.is_block_effect()
            || memory_effect_layout.is_read_effect() == memory_effect_layout.is_write_effect()
            || memory_effect_layout.access_byte_width() != 4
            || memory_effect_layout.transfer_count() == 0
            || memory_effect_layout.transfer_count() > u32::from(ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT as u8)
            || memory_effect_layout.source_start_offset() != 0
            || memory_effect_layout.destination_start_offset() != 0
            || memory_effect_layout.data_register_mask() == 0
            || memory_effect_layout.data_register_mask() & (1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0
        {
            return Ok(None);
        }
        let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
            return Ok(None);
        };
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return Ok(None);
        };
        if source_base_register_index != destination_base_register_index || source_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return Ok(None);
        }
        if memory_effect_layout.is_read_effect() && memory_effect_layout.data_register_mask() & (1u16 << source_base_register_index) != 0 {
            return Ok(None);
        }

        let transfer_word_count =
            u8::try_from(memory_effect_layout.transfer_count()).map_err(|_| DolrusError::new("gba machine prepared ARM block-transfer count exceeded u8"))?;
        let register_walk_plan = Arm7tdmiArmBlockDataTransferRegisterWalkPlan::new(memory_effect_layout.data_register_mask());
        if register_walk_plan.register_count() != transfer_word_count {
            return Ok(None);
        }
        for transfer_index in 0..transfer_word_count {
            let register_index = u8::try_from(register_walk_plan.register_index_at(transfer_index))
                .map_err(|_| DolrusError::new("gba machine prepared ARM block-transfer register index exceeded u8"))?;
            if memory_effect_layout.ordered_data_register_index(u32::from(transfer_index)) != Some(register_index) {
                return Ok(None);
            }
        }

        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }
        let Some(cached_decoded_instruction) = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)? else {
            return Ok(None);
        };
        if !prepared_arm_block_transfer_layout_matches_current_instruction(cached_decoded_instruction, source_base_register_index, memory_effect_layout)
            || !should_execute_arm_opcode(
                cached_decoded_instruction.raw_opcode_bits,
                self.arm7tdmi_register_file.program_status_register(),
            )
        {
            return Ok(None);
        }

        let base_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(source_base_register_index))?;
        let transfer_byte_count = u32::try_from(memory_effect_layout.transfer_byte_count())
            .map_err(|_| DolrusError::new("gba machine prepared ARM block-transfer byte count exceeded u32"))?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            transfer_byte_count,
            memory_effect_layout.block_transfer_increments_address(),
            memory_effect_layout.block_transfer_pre_indexes(),
        ) else {
            return Ok(None);
        };
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }

        let mut load_proofs = empty_direct_safe_arm_block_transfer_load_proofs();
        if memory_effect_layout.is_read_effect() {
            for transfer_index in 0..transfer_word_count {
                let Some(transfer_address) = checked_block_transfer_word_address(start_address, transfer_index) else {
                    return Ok(None);
                };
                let Some(load_proof) = self.prove_direct_safe_load_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                    return Ok(None);
                };
                load_proofs[usize::from(transfer_index)] = Some(load_proof);
            }
        } else {
            for transfer_index in 0..transfer_word_count {
                let Some(transfer_address) = checked_block_transfer_word_address(start_address, transfer_index) else {
                    return Ok(None);
                };
                if self
                    .memory_map
                    .direct_safe_word_store_surface(transfer_address)
                    .is_none()
                {
                    return Ok(None);
                }
            }
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
        let timing_outcome = if memory_effect_layout.is_read_effect() {
            direct_safe_load_block_transfer_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                start_address,
                transfer_word_count,
                self.arm7tdmi_game_pak_prefetch_state,
                self.arm7tdmi_timing_surface,
            )?
        } else {
            direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                start_address,
                transfer_word_count,
                self.arm7tdmi_game_pak_prefetch_state,
                self.arm7tdmi_timing_surface,
            )?
        };
        let total_cycle_count = timing_outcome.total_cycle_count();
        if total_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared ARM block-transfer instruction",
            ));
        }
        if total_cycle_count > max_cycle_count {
            return Ok(None);
        }

        if memory_effect_layout.is_read_effect() {
            for transfer_index in 0..transfer_word_count {
                let load_proof = load_proofs[usize::from(transfer_index)]
                    .ok_or_else(|| DolrusError::new("gba machine prepared ARM block-transfer proof was missing during execution"))?;
                let loaded_value = self
                    .memory_map
                    .load_direct_safe_word(load_proof.load_surface())?;
                let register_index = register_walk_plan.register_index_at(transfer_index);
                self.arm7tdmi_register_file
                    .write_register(register_index, loaded_value)?;
            }
        } else {
            for transfer_index in 0..transfer_word_count {
                let transfer_address = checked_block_transfer_word_address(start_address, transfer_index)
                    .ok_or_else(|| DolrusError::new("gba machine prepared ARM block-transfer address overflowed during execution"))?;
                let store_surface = self
                    .memory_map
                    .direct_safe_word_store_surface(transfer_address)
                    .ok_or_else(|| DolrusError::new("gba machine prepared ARM block-transfer store surface was no longer available"))?;
                let register_index = register_walk_plan.register_index_at(transfer_index);
                let stored_value = direct_safe_arm_store_value(register_index, self.arm7tdmi_register_file.read_register(register_index)?);
                self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(transfer_address, Arm7tdmiMemoryAccessWidth::Word);
                self.memory_map
                    .store_direct_safe_word(store_surface, stored_value)?;
            }
        }
        if memory_effect_layout.block_transfer_writes_back() {
            let base_writeback_value =
                direct_safe_arm_block_transfer_writeback_value(base_address, transfer_byte_count, memory_effect_layout.block_transfer_increments_address());
            self.arm7tdmi_register_file
                .write_register(usize::from(source_base_register_index), base_writeback_value)?;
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
                "gba machine prepared ARM block-transfer exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(1);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_block_transfer_execution(u64::from(transfer_byte_count));
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(total_cycle_count, 1, None)))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_thumb_load_multiple_layout_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
        memory_effect_layout: emulation_common_effect_graph::EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || execution_mode != ArmExecutionMode::Thumb
            || max_cycle_count == 0
            || prepared_block_memory_op_count != 1
            || !memory_effect_layout.is_block_effect()
            || !memory_effect_layout.is_read_effect()
            || memory_effect_layout.is_write_effect()
            || memory_effect_layout.access_byte_width() != 4
            || memory_effect_layout.transfer_count() == 0
            || memory_effect_layout.transfer_count() > u32::from(ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT as u8)
            || memory_effect_layout.source_start_offset() != 0
            || memory_effect_layout.destination_start_offset() != 0
            || !memory_effect_layout.block_transfer_increments_address()
            || memory_effect_layout.block_transfer_pre_indexes()
            || !memory_effect_layout.block_transfer_writes_back()
        {
            return Ok(None);
        }
        let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
            return Ok(None);
        };
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return Ok(None);
        };
        if source_base_register_index != destination_base_register_index || memory_effect_layout.data_register_mask() == 0 {
            return Ok(None);
        }
        let loads_program_counter = memory_effect_layout.data_register_mask() & (1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0;
        let is_load_multiple = !loads_program_counter && destination_base_register_index <= 7 && memory_effect_layout.data_register_mask() & !0x00FF == 0;
        let is_pop = destination_base_register_index == ARM_STACK_POINTER_REGISTER_INDEX as u8
            && memory_effect_layout.data_register_mask() & !((1u16 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) | 0x00FF) == 0;
        if (!is_load_multiple && !is_pop) || memory_effect_layout.data_register_mask() & (1u16 << destination_base_register_index) != 0 {
            return Ok(None);
        }

        let transfer_word_count = u8::try_from(memory_effect_layout.transfer_count())
            .map_err(|_| DolrusError::new("gba machine prepared Thumb load-multiple transfer count exceeded u8"))?;
        let register_walk_plan = Arm7tdmiThumbBlockDataTransferRegisterWalkPlan::new(memory_effect_layout.data_register_mask());
        if register_walk_plan.register_count() != transfer_word_count {
            return Ok(None);
        }
        for transfer_index in 0..transfer_word_count {
            let register_index = u8::try_from(register_walk_plan.register_index_at(transfer_index))
                .map_err(|_| DolrusError::new("gba machine prepared Thumb load-multiple register index exceeded u8"))?;
            if memory_effect_layout.ordered_data_register_index(u32::from(transfer_index)) != Some(register_index) {
                return Ok(None);
            }
        }

        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }
        let Some(cached_decoded_instruction) = self.peek_cached_arm7tdmi_decoded_instruction_for_standard_execution_source(standard_execution_source)? else {
            return Ok(None);
        };
        if !prepared_thumb_block_transfer_layout_matches_current_instruction(cached_decoded_instruction, destination_base_register_index, memory_effect_layout)
        {
            return Ok(None);
        }

        let base_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(destination_base_register_index))?;
        if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
            return Ok(None);
        }
        let transfer_byte_count = u32::try_from(memory_effect_layout.transfer_byte_count())
            .map_err(|_| DolrusError::new("gba machine prepared Thumb load-multiple transfer byte count exceeded u32"))?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            transfer_byte_count,
            memory_effect_layout.block_transfer_increments_address(),
            memory_effect_layout.block_transfer_pre_indexes(),
        ) else {
            return Ok(None);
        };
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }

        let mut load_proofs = empty_direct_safe_arm_block_transfer_load_proofs();
        for transfer_index in 0..transfer_word_count {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(None);
            };
            let Some(load_proof) = self.prove_direct_safe_load_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                return Ok(None);
            };
            load_proofs[usize::from(transfer_index)] = Some(load_proof);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
        let timing_outcome = if loads_program_counter {
            let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new_with_timing_surface(
                fetch_kind,
                instruction_address,
                execution_mode,
                instruction_fetch_timing_plan.access_width(),
                instruction_fetch_timing_plan.access_region(),
                self.arm7tdmi_game_pak_prefetch_state,
                self.arm7tdmi_timing_surface,
            );
            cycle_counter.record_current_instruction_fetch_with_current_timing_surface()?;
            cycle_counter.buffer_block_transfer_prefetch_overlap();
            for transfer_index in 0..transfer_word_count {
                let transfer_address = checked_thumb_block_transfer_word_address(start_address, transfer_index)
                    .ok_or_else(|| DolrusError::new("gba machine prepared Thumb load-multiple transfer address overflowed during timing"))?;
                cycle_counter.record_data_load_with_current_timing_surface(transfer_address, Arm7tdmiMemoryAccessWidth::Word)?;
            }
            cycle_counter.record_block_data_transfer_timing_correction_with_current_timing_surface(true, transfer_word_count)?;
            cycle_counter.record_data_access_fetch_penalty_with_current_timing_surface()?;
            let target_instruction_address = self.memory_map.load_direct_safe_word(
                load_proofs[usize::from(transfer_word_count.saturating_sub(1))]
                    .ok_or_else(|| DolrusError::new("gba machine prepared Thumb PC load proof was missing during timing"))?
                    .load_surface(),
            )? & THUMB_BLOCK_DATA_TRANSFER_TARGET_MASK;
            cycle_counter.record_control_transfer_pipeline_refill_with_current_timing_surface(target_instruction_address, ArmExecutionMode::Thumb)?;
            cycle_counter.finish()
        } else {
            direct_safe_load_block_transfer_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                start_address,
                transfer_word_count,
                self.arm7tdmi_game_pak_prefetch_state,
                self.arm7tdmi_timing_surface,
            )?
        };
        let total_cycle_count = timing_outcome.total_cycle_count();
        if total_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb load-multiple instruction",
            ));
        }
        if total_cycle_count > max_cycle_count {
            return Ok(None);
        }

        for transfer_index in 0..transfer_word_count {
            let load_proof = load_proofs[usize::from(transfer_index)]
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb load-multiple proof was missing during execution"))?;
            let loaded_value = self
                .memory_map
                .load_direct_safe_word(load_proof.load_surface())?;
            let register_index = register_walk_plan.register_index_at(transfer_index);
            self.arm7tdmi_register_file
                .write_register(register_index, loaded_value)?;
        }
        let base_writeback_value =
            direct_safe_arm_block_transfer_writeback_value(base_address, transfer_byte_count, memory_effect_layout.block_transfer_increments_address());
        self.arm7tdmi_register_file
            .write_register(usize::from(destination_base_register_index), base_writeback_value)?;
        if loads_program_counter {
            let target_instruction_address = self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
                & THUMB_BLOCK_DATA_TRANSFER_TARGET_MASK;
            prepare_program_counter_for_control_transfer(&mut self.arm7tdmi_register_file, target_instruction_address, ArmExecutionMode::Thumb)?;
        } else {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
        }

        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if loads_program_counter {
            self.clear_active_arm7tdmi_block_cursor();
            self.latch_external_bios_prefetch_after_bios_control_transfer(instruction_address)?;
            self.arm7tdmi_sequential_fetch_queue.clear();
        } else {
            self.arm7tdmi_sequential_fetch_queue
                .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);
        }

        if !loads_program_counter {
            let actual_exit_address = self
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            if actual_exit_address != static_exit_program_counter {
                return Err(DolrusError::new(format!(
                    "gba machine prepared Thumb load-multiple exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
                )));
            }
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(1);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_block_transfer_execution(u64::from(transfer_byte_count));
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(total_cycle_count, 1, None)))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_thumb_store_multiple_layout_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_block_memory_op_count: u16,
        static_exit_program_counter: u32,
        memory_effect_layout: emulation_common_effect_graph::EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled()
            || execution_mode != ArmExecutionMode::Thumb
            || max_cycle_count == 0
            || prepared_block_memory_op_count != 1
            || !memory_effect_layout.is_block_effect()
            || !memory_effect_layout.is_write_effect()
            || memory_effect_layout.is_read_effect()
            || memory_effect_layout.access_byte_width() != 4
            || memory_effect_layout.transfer_count() == 0
            || memory_effect_layout.transfer_count() > u32::from(ARM_BLOCK_TRANSFER_MAX_REGISTER_COUNT as u8)
            || memory_effect_layout.source_start_offset() != 0
            || memory_effect_layout.destination_start_offset() != 0
            || !memory_effect_layout.block_transfer_writes_back()
        {
            return Ok(None);
        }
        let Some(source_base_register_index) = memory_effect_layout.source_base_register_index() else {
            return Ok(None);
        };
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return Ok(None);
        };
        if source_base_register_index != destination_base_register_index || memory_effect_layout.data_register_mask() == 0 {
            return Ok(None);
        }
        let is_store_multiple = destination_base_register_index <= 7
            && memory_effect_layout.block_transfer_increments_address()
            && !memory_effect_layout.block_transfer_pre_indexes()
            && memory_effect_layout.data_register_mask() & !0x00FF == 0
            && memory_effect_layout.data_register_mask() & (1u16 << destination_base_register_index) == 0;
        let is_push = destination_base_register_index == ARM_STACK_POINTER_REGISTER_INDEX as u8
            && !memory_effect_layout.block_transfer_increments_address()
            && memory_effect_layout.block_transfer_pre_indexes()
            && memory_effect_layout.data_register_mask() & !((1u16 << 14) | 0x00FF) == 0;
        if !is_store_multiple && !is_push {
            return Ok(None);
        }

        let transfer_word_count = u8::try_from(memory_effect_layout.transfer_count())
            .map_err(|_| DolrusError::new("gba machine prepared Thumb store-multiple transfer count exceeded u8"))?;
        let register_walk_plan = Arm7tdmiThumbBlockDataTransferRegisterWalkPlan::new(memory_effect_layout.data_register_mask());
        if register_walk_plan.register_count() != transfer_word_count {
            return Ok(None);
        }
        for transfer_index in 0..transfer_word_count {
            let register_index = u8::try_from(register_walk_plan.register_index_at(transfer_index))
                .map_err(|_| DolrusError::new("gba machine prepared Thumb store-multiple register index exceeded u8"))?;
            if memory_effect_layout.ordered_data_register_index(u32::from(transfer_index)) != Some(register_index) {
                return Ok(None);
            }
        }

        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }

        let base_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(destination_base_register_index))?;
        if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
            return Ok(None);
        }
        let transfer_byte_count = u32::try_from(memory_effect_layout.transfer_byte_count())
            .map_err(|_| DolrusError::new("gba machine prepared Thumb store-multiple transfer byte count exceeded u32"))?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            transfer_byte_count,
            memory_effect_layout.block_transfer_increments_address(),
            memory_effect_layout.block_transfer_pre_indexes(),
        ) else {
            return Ok(None);
        };
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }

        for transfer_index in 0..transfer_word_count {
            let Some(transfer_address) = checked_thumb_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(None);
            };
            if self
                .memory_map
                .direct_safe_word_store_surface(transfer_address)
                .is_none()
            {
                return Ok(None);
            }
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let instruction_fetch_timing_plan = static_instruction_fetch_timing_plan(instruction_address, execution_mode);
        let timing_outcome = direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            instruction_fetch_timing_plan.access_width(),
            start_address,
            transfer_word_count,
            self.arm7tdmi_game_pak_prefetch_state,
            self.arm7tdmi_timing_surface,
        )?;
        let total_cycle_count = timing_outcome.total_cycle_count();
        if total_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba machine ARM7TDMI timing recorded a zero-cycle prepared Thumb store-multiple instruction",
            ));
        }
        if total_cycle_count > max_cycle_count {
            return Ok(None);
        }

        for transfer_index in 0..transfer_word_count {
            let transfer_address = checked_thumb_block_transfer_word_address(start_address, transfer_index)
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb store-multiple transfer address overflowed during execution"))?;
            let store_surface = self
                .memory_map
                .direct_safe_word_store_surface(transfer_address)
                .ok_or_else(|| DolrusError::new("gba machine prepared Thumb store-multiple store surface was no longer available"))?;
            let register_index = register_walk_plan.register_index_at(transfer_index);
            let stored_value = self.arm7tdmi_register_file.read_register(register_index)?;
            self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(transfer_address, Arm7tdmiMemoryAccessWidth::Word);
            self.memory_map
                .store_direct_safe_word(store_surface, stored_value)?;
        }
        let base_writeback_value =
            direct_safe_arm_block_transfer_writeback_value(base_address, transfer_byte_count, memory_effect_layout.block_transfer_increments_address());
        self.arm7tdmi_register_file
            .write_register(usize::from(destination_base_register_index), base_writeback_value)?;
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
                "gba machine prepared Thumb store-multiple exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(1);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_block_transfer_execution(u64::from(transfer_byte_count));
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(total_cycle_count, 1, None)))
    }
}
