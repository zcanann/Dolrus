use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmBlockDataTransferBaseWriteback, Arm7tdmiArmBlockDataTransferExecutionOutcome, Arm7tdmiArmBlockDataTransferOpcode,
    Arm7tdmiArmOpcodeExecutionOutcome, Arm7tdmiDecodedArmBlockDataTransferOpcode, Arm7tdmiMemoryAccessWidth,
};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_arm_interpreter::should_execute_arm_opcode;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::{GbaMachineArm7tdmiActiveBlockTailCursor, GbaMachineArm7tdmiActiveBlockTailInstructionStep};
use super::arm7tdmi_block_transfer_address::{
    checked_block_transfer_word_address, direct_safe_arm_block_transfer_start_address, direct_safe_arm_block_transfer_writeback_value,
};
use super::arm7tdmi_block_transfer_execution_plan::{GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation, GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan};
use super::arm7tdmi_block_transfer_surface_set::{empty_direct_safe_arm_block_transfer_load_proofs, empty_direct_safe_arm_block_transfer_store_surfaces};
use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind};
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_performance_handler_kind::performance_handler_kind;
use super::arm7tdmi_store_value::direct_safe_arm_store_value;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionFetchTimingPlan, direct_safe_load_block_transfer_materialized_instruction_timing_outcome,
    direct_safe_store_block_transfer_materialized_instruction_timing_outcome,
};
use crate::gba_machine_arm7tdmi_instruction_step::{GbaMachineArm7tdmiInstructionExecutionOutcome, GbaMachineArm7tdmiInstructionStep};
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiBlockFallbackReason;

impl GbaMachine {
    pub(super) fn execute_direct_safe_arm_block_data_transfer_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(block_transfer_plan) = self.prove_current_executable_direct_safe_arm_block_transfer_plan_for_cursor(active_block_tail_cursor)? else {
            return Ok(None);
        };

        self.execute_proven_direct_safe_arm_block_transfer_from_active_block_tail_cursor(active_block_tail_cursor, &block_transfer_plan)
    }

    pub(super) fn prove_current_executable_direct_safe_arm_block_transfer_plan_for_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DiagnosticsEnabled);
            return Ok(None);
        }

        let block_transfer_plan = if let Some(block_transfer_plan) =
            self.prove_direct_safe_arm_load_multiple_no_program_counter_block_transfer(active_block_tail_cursor, true)?
        {
            block_transfer_plan
        } else if let Some(block_transfer_plan) = self.prove_direct_safe_arm_store_multiple_no_program_counter_block_transfer(active_block_tail_cursor, true)? {
            block_transfer_plan
        } else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::DirectSafeMemoryPlanMissing);
            self.arm7tdmi_performance_counters
                .record_direct_safe_memory_plan_missing_handler(performance_handler_kind(active_block_tail_cursor.decoded_instruction().handler_kind));
            return Ok(None);
        };
        Ok(Some(block_transfer_plan))
    }

    pub(super) fn prove_direct_safe_arm_block_transfer_plan_for_cached_instruction(
        &self,
        cached_decoded_instruction: CachedDecodedInstruction,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        if cached_decoded_instruction.handler_kind != DecodedHandlerKind::ArmBlockDataTransfer {
            return Ok(None);
        }
        if !should_execute_arm_opcode(
            cached_decoded_instruction.raw_opcode_bits,
            self.arm7tdmi_register_file.program_status_register(),
        ) {
            return Ok(None);
        }
        let Some(decoded_block_data_transfer_opcode) = cached_decoded_instruction
            .arm_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };

        if let Some(block_transfer_plan) =
            self.prove_direct_safe_arm_load_multiple_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)?
        {
            return Ok(Some(block_transfer_plan));
        }
        self.prove_direct_safe_arm_store_multiple_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)
    }

    pub(super) fn prove_trusted_executable_direct_safe_arm_block_transfer_plan_for_cursor(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            return Ok(None);
        }

        let block_transfer_plan =
            if let Some(block_transfer_plan) = self.prove_direct_safe_arm_load_multiple_no_program_counter_block_transfer(active_block_tail_cursor, false)? {
                block_transfer_plan
            } else if let Some(block_transfer_plan) =
                self.prove_direct_safe_arm_store_multiple_no_program_counter_block_transfer(active_block_tail_cursor, false)?
            {
                block_transfer_plan
            } else {
                return Ok(None);
            };
        Ok(Some(block_transfer_plan))
    }

    pub(super) fn execute_proven_direct_safe_arm_block_transfer_from_active_block_tail_cursor(
        &mut self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        block_transfer_plan: &GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailInstructionStep>, DolrusError> {
        let Some(consumed_tail_cursor) = self.consume_trusted_active_arm7tdmi_block_tail_cursor_with_next(active_block_tail_cursor)? else {
            self.arm7tdmi_performance_counters
                .record_fallback_reason(GbaMachineArm7tdmiBlockFallbackReason::ActiveCursorMissing);
            return Ok(None);
        };
        let cached_decoded_instruction = consumed_tail_cursor.decoded_instruction();
        let instruction_address = consumed_tail_cursor.instruction_address();
        let instruction_fetch_timing_plan = consumed_tail_cursor.instruction_fetch_timing_plan();
        let execution_mode = consumed_tail_cursor.execution_mode();
        let next_tail_cursor = consumed_tail_cursor.next_tail_cursor();
        self.execute_proven_direct_safe_arm_block_transfer_from_cached_instruction(
            cached_decoded_instruction,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
            next_tail_cursor,
            block_transfer_plan,
        )
        .map(Some)
    }

    pub(in crate::gba_machine) fn execute_direct_safe_arm_block_transfer_from_standard_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
    ) -> Result<Option<GbaMachineArm7tdmiInstructionStep>, DolrusError> {
        let Some(block_transfer_plan) = self.prove_direct_safe_arm_block_transfer_plan_for_cached_instruction(cached_decoded_instruction)? else {
            return Ok(None);
        };
        let (instruction_step, _) = self
            .execute_proven_direct_safe_arm_block_transfer_from_cached_instruction(
                cached_decoded_instruction,
                instruction_address,
                instruction_fetch_timing_plan,
                execution_mode,
                None,
                &block_transfer_plan,
            )?
            .into_parts();
        Ok(Some(instruction_step))
    }

    fn execute_proven_direct_safe_arm_block_transfer_from_cached_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
        next_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
        block_transfer_plan: &GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan,
    ) -> Result<GbaMachineArm7tdmiActiveBlockTailInstructionStep, DolrusError> {
        let instruction_access_width = instruction_fetch_timing_plan.access_width();
        if execution_mode != ArmExecutionMode::Arm {
            return Err(DolrusError::new("gba machine direct-safe ARM block-transfer execution mode mismatch"));
        }

        #[cfg(test)]
        {
            self.arm7tdmi_active_block_burst_execution_count = self
                .arm7tdmi_active_block_burst_execution_count
                .saturating_add(1);
            self.arm7tdmi_runtime_safe_active_block_fast_execution_count = self
                .arm7tdmi_runtime_safe_active_block_fast_execution_count
                .saturating_add(1);
            self.arm7tdmi_direct_safe_memory_plan_execution_count = self
                .arm7tdmi_direct_safe_memory_plan_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_direct_safe_memory_plan_instruction();
        self.arm7tdmi_performance_counters
            .record_direct_safe_arm_block_transfer_instruction(instruction_address, block_transfer_plan.transfer_word_count);

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty() {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        let (timing_outcome, execution_outcome, next_tail_cursor) = match block_transfer_plan.operation {
            GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Load => {
                for transfer_index in 0..block_transfer_plan.register_walk_plan.register_count() {
                    let load_proof = block_transfer_plan.load_proof_for_transfer(transfer_index)?;
                    let loaded_value = self
                        .memory_map
                        .load_direct_safe_word(load_proof.load_surface())?;
                    let register_index = block_transfer_plan
                        .register_walk_plan
                        .register_index_at(transfer_index);
                    self.arm7tdmi_register_file
                        .write_register(register_index, loaded_value)?;
                }
                if let Some(base_writeback) = block_transfer_plan.base_writeback {
                    self.arm7tdmi_register_file
                        .write_register(base_writeback.register_index, base_writeback.value)?;
                }
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;

                let timing_outcome = direct_safe_load_block_transfer_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    block_transfer_plan.start_address,
                    block_transfer_plan.transfer_word_count,
                    game_pak_prefetch_state,
                    timing_surface,
                )?;
                let execution_outcome = GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer(
                    Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple {
                        register_list: block_transfer_plan.register_list,
                        base_writeback: block_transfer_plan.base_writeback,
                        used_user_register_bank: false,
                        restored_program_status_register: None,
                        loaded_program_counter: None,
                    },
                ));

                (timing_outcome, execution_outcome, next_tail_cursor)
            }
            GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Store => {
                for transfer_index in 0..block_transfer_plan.register_walk_plan.register_count() {
                    let transfer_address = checked_block_transfer_word_address(block_transfer_plan.start_address, transfer_index)
                        .ok_or_else(|| DolrusError::new("gba machine direct-safe ARM block-transfer address overflowed after proof"))?;
                    let store_surface = block_transfer_plan.store_surface_for_transfer(transfer_index)?;
                    let register_index = block_transfer_plan
                        .register_walk_plan
                        .register_index_at(transfer_index);
                    let stored_value = direct_safe_arm_store_value(register_index, self.arm7tdmi_register_file.read_register(register_index)?);
                    self.invalidate_arm7tdmi_decode_cache_for_work_ram_write(transfer_address, Arm7tdmiMemoryAccessWidth::Word);
                    self.memory_map
                        .store_direct_safe_word(store_surface, stored_value)?;
                }
                if let Some(base_writeback) = block_transfer_plan.base_writeback {
                    self.arm7tdmi_register_file
                        .write_register(base_writeback.register_index, base_writeback.value)?;
                }
                advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;
                let next_tail_cursor = if self.active_arm7tdmi_block_cursor_is_active() {
                    next_tail_cursor
                } else {
                    None
                };

                let timing_outcome = direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
                    fetch_kind,
                    instruction_address,
                    instruction_fetch_timing_plan,
                    instruction_access_width,
                    block_transfer_plan.start_address,
                    block_transfer_plan.transfer_word_count,
                    game_pak_prefetch_state,
                    timing_surface,
                )?;
                let execution_outcome = GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer(
                    Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple {
                        register_list: block_transfer_plan.register_list,
                        base_writeback: block_transfer_plan.base_writeback,
                        used_user_register_bank: false,
                    },
                ));

                (timing_outcome, execution_outcome, next_tail_cursor)
            }
        };
        self.arm7tdmi_game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .advance_after_sequential_execution(&mut self.memory_map, execution_mode, instruction_address);
        let instruction_step = GbaMachineArm7tdmiInstructionStep::new(
            timing_outcome.total_cycle_count(),
            execution_mode,
            instruction_address,
            cached_decoded_instruction.raw_opcode_bits,
            execution_outcome,
            None,
        );

        Ok(GbaMachineArm7tdmiActiveBlockTailInstructionStep::new(instruction_step, next_tail_cursor))
    }

    fn prove_direct_safe_arm_load_multiple_no_program_counter_block_transfer(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        require_current_execution: bool,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        if require_current_execution && !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }
        if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Arm {
            return Ok(None);
        }
        if !should_execute_arm_opcode(
            active_block_tail_cursor.decoded_instruction().raw_opcode_bits,
            self.arm7tdmi_register_file.program_status_register(),
        ) {
            return Ok(None);
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .arm_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };
        self.prove_direct_safe_arm_load_multiple_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)
    }

    fn prove_direct_safe_arm_load_multiple_no_program_counter_decoded_block_transfer(
        &self,
        decoded_block_data_transfer_opcode: Arm7tdmiDecodedArmBlockDataTransferOpcode,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        let Arm7tdmiArmBlockDataTransferOpcode::Load {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank: false,
            writeback,
        } = decoded_block_data_transfer_opcode.opcode()
        else {
            return Ok(None);
        };
        if register_list == 0
            || base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX
            || decoded_block_data_transfer_opcode.loads_program_counter()
            || decoded_block_data_transfer_opcode.load_skips_base_writeback()
        {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            decoded_block_data_transfer_opcode.transferred_bytes(),
            increment_address,
            pre_index,
        ) else {
            return Ok(None);
        };
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }

        let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();
        let mut load_proofs = empty_direct_safe_arm_block_transfer_load_proofs();
        for transfer_index in 0..register_walk_plan.register_count() {
            let Some(transfer_address) = checked_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(None);
            };
            let Some(load_proof) = self.prove_direct_safe_load_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)? else {
                return Ok(None);
            };
            load_proofs[usize::from(transfer_index)] = Some(load_proof);
        }

        let base_writeback = if writeback {
            Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
                register_index: base_register_index,
                value: direct_safe_arm_block_transfer_writeback_value(base_address, decoded_block_data_transfer_opcode.transferred_bytes(), increment_address),
            })
        } else {
            None
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan {
            base_register_index,
            base_writeback,
            load_proofs,
            operation: GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Load,
            register_list,
            register_walk_plan,
            start_address,
            store_surfaces: empty_direct_safe_arm_block_transfer_store_surfaces(),
            transfer_word_count: register_walk_plan.register_count(),
        }))
    }

    fn prove_direct_safe_arm_store_multiple_no_program_counter_block_transfer(
        &self,
        active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        require_current_execution: bool,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        if require_current_execution && !self.direct_safe_active_tail_cursor_matches_current_execution(active_block_tail_cursor)? {
            return Ok(None);
        }
        if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Arm {
            return Ok(None);
        }
        if !should_execute_arm_opcode(
            active_block_tail_cursor.decoded_instruction().raw_opcode_bits,
            self.arm7tdmi_register_file.program_status_register(),
        ) {
            return Ok(None);
        }

        let Some(decoded_block_data_transfer_opcode) = active_block_tail_cursor
            .decoded_instruction()
            .arm_block_data_transfer_opcode
            .decoded_opcode()
        else {
            return Ok(None);
        };
        self.prove_direct_safe_arm_store_multiple_no_program_counter_decoded_block_transfer(decoded_block_data_transfer_opcode)
    }

    fn prove_direct_safe_arm_store_multiple_no_program_counter_decoded_block_transfer(
        &self,
        decoded_block_data_transfer_opcode: Arm7tdmiDecodedArmBlockDataTransferOpcode,
    ) -> Result<Option<GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan>, DolrusError> {
        let Arm7tdmiArmBlockDataTransferOpcode::Store {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank: false,
            writeback,
        } = decoded_block_data_transfer_opcode.opcode()
        else {
            return Ok(None);
        };
        if register_list == 0 || base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX || register_list & (1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0 {
            return Ok(None);
        }

        let base_address = self.arm7tdmi_register_file.read_register(base_register_index)?;
        let Some(start_address) = direct_safe_arm_block_transfer_start_address(
            base_address,
            decoded_block_data_transfer_opcode.transferred_bytes(),
            increment_address,
            pre_index,
        ) else {
            return Ok(None);
        };
        if start_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(start_address) {
            return Ok(None);
        }

        let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();
        let mut store_surfaces = empty_direct_safe_arm_block_transfer_store_surfaces();
        for transfer_index in 0..register_walk_plan.register_count() {
            let Some(transfer_address) = checked_block_transfer_word_address(start_address, transfer_index) else {
                return Ok(None);
            };
            let Some(store_surface) = self.memory_map.direct_safe_word_store_surface(transfer_address) else {
                return Ok(None);
            };
            store_surfaces[usize::from(transfer_index)] = Some(store_surface);
        }
        let base_writeback = if writeback {
            Some(Arm7tdmiArmBlockDataTransferBaseWriteback {
                register_index: base_register_index,
                value: direct_safe_arm_block_transfer_writeback_value(base_address, decoded_block_data_transfer_opcode.transferred_bytes(), increment_address),
            })
        } else {
            None
        };

        Ok(Some(GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan {
            base_register_index,
            base_writeback,
            load_proofs: empty_direct_safe_arm_block_transfer_load_proofs(),
            operation: GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Store,
            register_list,
            register_walk_plan,
            start_address,
            store_surfaces,
            transfer_word_count: register_walk_plan.register_count(),
        }))
    }

    pub(super) fn direct_safe_arm_block_transfer_plan_is_current(
        &self,
        block_transfer_plan: &GbaMachineArm7tdmiDirectSafeArmBlockTransferPlan,
    ) -> Result<bool, DolrusError> {
        if !matches!(block_transfer_plan.operation, GbaMachineArm7tdmiDirectSafeArmBlockTransferOperation::Load) {
            return Ok(true);
        }

        for transfer_index in 0..block_transfer_plan.register_walk_plan.register_count() {
            if !self.direct_safe_load_proof_is_current(block_transfer_plan.load_proof_for_transfer(transfer_index)?)? {
                return Ok(false);
            }
        }

        Ok(true)
    }
}
