use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemory;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_bulk_memory_plan_execution::{GbaMachineArm7tdmiPreparedBulkCopyRunContract, GbaMachineArm7tdmiPreparedBulkFillRunContract};
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, direct_safe_load_materialized_instruction_timing_outcome, direct_safe_store_materialized_instruction_timing_outcome,
};

impl GbaMachine {
    pub(super) fn try_execute_prepared_bulk_fill_active_block_tail_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedBulkFillRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let runtime_contract = run_contract.runtime_contract();
        if runtime_contract.max_cycle_count() == 0 || self.execution_diagnostics_enabled() {
            return Ok(None);
        }

        if !runtime_contract.validate_current_execution(self)? {
            return Ok(None);
        }

        let prepared_fill = run_contract.prepared_fill();
        let consumed_op_count = runtime_contract.consumed_op_count();
        let executed_instruction_count = runtime_contract.executed_instruction_count();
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
            let Some(instruction_timing) = runtime_contract.trusted_instruction_timing_after_op_count(self, transfer_index) else {
                return Ok(None);
            };
            let transfer_index = u32::from(transfer_index);
            let data_address = prepared_fill
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared bulk fill data address overflowed during timing"))?;
            let instruction_fetch_timing_plan = instruction_timing.instruction_fetch_timing_plan();
            let timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                instruction_timing.instruction_address(),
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
            if total_cycle_count > runtime_contract.max_cycle_count() {
                return Ok(None);
            }
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(instruction_timing.instruction_address());
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };

        self.execute_prepared_bulk_serial_memory_commit(
            runtime_contract.member_payload_ref(),
            prepared_fill.lowered_effect_group_payload(runtime_contract.instruction_address()),
            prepared_fill.footprints(),
            true,
        )?;
        for _ in 0..executed_instruction_count {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, runtime_contract.execution_mode())?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, runtime_contract.execution_mode(), last_instruction_address);

        let next_tail_cursor = runtime_contract.advance_after_trusted_run(self)?;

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
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let runtime_contract = run_contract.runtime_contract();
        if runtime_contract.max_cycle_count() == 0 || self.execution_diagnostics_enabled() {
            return Ok(None);
        }

        if !runtime_contract.validate_current_execution(self)? {
            return Ok(None);
        }

        let prepared_copy = run_contract.prepared_copy();
        let executed_instruction_count = runtime_contract.executed_instruction_count();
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
            let Some(load_instruction_timing) = runtime_contract.trusted_instruction_timing_after_op_count(self, load_op_offset) else {
                return Ok(None);
            };
            let Some(store_instruction_timing) = runtime_contract.trusted_instruction_timing_after_op_count(self, store_op_offset) else {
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

            let load_fetch_timing_plan = load_instruction_timing.instruction_fetch_timing_plan();
            let load_timing_outcome = direct_safe_load_materialized_instruction_timing_outcome(
                fetch_kind,
                load_instruction_timing.instruction_address(),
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
            if total_cycle_count > runtime_contract.max_cycle_count() {
                return Ok(None);
            }
            game_pak_prefetch_state = load_timing_outcome.game_pak_prefetch_state();
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;

            let store_fetch_timing_plan = store_instruction_timing.instruction_fetch_timing_plan();
            let store_timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                fetch_kind,
                store_instruction_timing.instruction_address(),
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
            if total_cycle_count > runtime_contract.max_cycle_count() {
                return Ok(None);
            }
            game_pak_prefetch_state = store_timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(store_instruction_timing.instruction_address());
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

        self.execute_prepared_bulk_serial_memory_commit(
            runtime_contract.member_payload_ref(),
            prepared_copy.lowered_effect_group_payload(runtime_contract.instruction_address()),
            prepared_copy.footprints(),
            true,
        )?;
        self.arm7tdmi_register_file
            .write_register(usize::from(prepared_copy.data_register_index()), final_data_value)?;
        for _ in 0..executed_instruction_count {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, runtime_contract.execution_mode())?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, runtime_contract.execution_mode(), last_instruction_address);

        let next_tail_cursor = runtime_contract.advance_after_trusted_run(self)?;

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_copy_execution(prepared_copy.transfer_byte_count());
        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            executed_instruction_count,
            next_tail_cursor,
        )))
    }
}
