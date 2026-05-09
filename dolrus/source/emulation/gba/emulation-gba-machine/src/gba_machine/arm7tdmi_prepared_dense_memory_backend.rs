use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;
use emulation_common_effect_graph::{EffectGraphBulkMemoryPlanKind, EffectGraphMemoryEffectLayout, EffectGraphPreparedEffectGroupMemberPayloadRef};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_bulk_memory_plan_execution::GbaMachineArm7tdmiBulkMemoryPlanExecutionResult;
use super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult;
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_prepared_bulk_execution::{GbaMachineArm7tdmiPreparedBulkCopyExecution, GbaMachineArm7tdmiPreparedBulkFillExecution};
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, direct_safe_load_materialized_instruction_timing_outcome, direct_safe_store_materialized_instruction_timing_outcome,
};

impl GbaMachine {
    pub(in crate::gba_machine) fn try_execute_prepared_static_table_init_effect_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled() || run_contract.max_cycle_count() == 0 {
            return Ok(None);
        }
        if memory_effect_layout.source_base_register_index().is_some()
            || memory_effect_layout.data_register_index().is_some()
            || memory_effect_layout.ordered_data_register_slots() == 0
            || memory_effect_layout.transfer_count() != u32::from(run_contract.op_count())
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

        if !run_contract.validate_current_execution(self)? {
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
            let transfer_op_index =
                u16::try_from(transfer_index).map_err(|_| DolrusError::new("gba machine prepared static table-init op index exceeded u16"))?;
            let instruction_address = run_contract.instruction_address_for_op_index(transfer_op_index)?;
            let instruction_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(transfer_op_index)?;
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
            if total_cycle_count > run_contract.max_cycle_count() {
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
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, run_contract.execution_mode())?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), last_instruction_address);

        run_contract.validate_static_exit(self, "prepared static table-init")?;

        let executed_instruction_count = memory_effect_layout.transfer_count();
        let transfer_byte_count = u64::from(executed_instruction_count).saturating_mul(u64::from(access_byte_width));
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_table_init_execution(transfer_byte_count);
        Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)))
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_bulk_memory_effect_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            return Ok(None);
        }
        if !run_contract.validate_current_execution(self)? {
            return Ok(None);
        }

        let bulk_memory_plan = self.static_arm7tdmi_bulk_memory_plan_for_execution_address(run_contract.instruction_address(), run_contract.execution_mode());
        if bulk_memory_plan.is_noop() {
            return Ok(None);
        }
        let prepared_op_count = u32::from(run_contract.op_count());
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
                if u32::from(run_contract.op_count()) != prepared_fill.transfer_count() {
                    return Ok(None);
                }
                self.try_execute_prepared_static_bulk_fill_execution(run_contract, prepared_fill)
            }
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedCopy(prepared_copy) => {
                if u32::from(run_contract.op_count()) != prepared_copy.transfer_count().saturating_mul(2) {
                    return Ok(None);
                }
                self.try_execute_prepared_static_bulk_copy_execution(run_contract, prepared_copy)
            }
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::Fallback => Ok(None),
        }
    }

    fn try_execute_prepared_static_bulk_fill_execution(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        prepared_fill: GbaMachineArm7tdmiPreparedBulkFillExecution,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let executed_instruction_count = prepared_fill.transfer_count();
        if run_contract.max_cycle_count() == 0 || executed_instruction_count == 0 {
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
            let transfer_op_index =
                u16::try_from(transfer_index).map_err(|_| DolrusError::new("gba machine prepared static bulk fill op index exceeded u16"))?;
            let instruction_address = run_contract.instruction_address_for_op_index(transfer_op_index)?;
            let data_address = prepared_fill
                .destination_start_address()
                .checked_add(transfer_index.saturating_mul(access_byte_width))
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk fill data address overflowed during timing"))?;
            let instruction_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(transfer_op_index)?;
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
            if total_cycle_count > run_contract.max_cycle_count() {
                return Ok(None);
            }
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(instruction_address);
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };

        let source_instruction_count = u16::try_from(executed_instruction_count)
            .map_err(|_| DolrusError::new("gba machine prepared static bulk fill source instruction count exceeded u16"))?;
        self.execute_prepared_bulk_serial_memory_commit(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(u64::from(run_contract.instruction_address()), source_instruction_count),
            prepared_fill.lowered_effect_group_payload(run_contract.instruction_address()),
            prepared_fill.footprints(),
            false,
        )?;
        for _ in 0..executed_instruction_count {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, run_contract.execution_mode())?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), last_instruction_address);

        run_contract.validate_static_exit(self, "prepared static bulk fill")?;

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_fill_execution(prepared_fill.transfer_byte_count());
        Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)))
    }

    fn try_execute_prepared_static_bulk_copy_execution(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        prepared_copy: GbaMachineArm7tdmiPreparedBulkCopyExecution,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let executed_instruction_count = prepared_copy.transfer_count().saturating_mul(2);
        if run_contract.max_cycle_count() == 0 || executed_instruction_count == 0 {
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
            let load_op_index =
                u16::try_from(load_op_index).map_err(|_| DolrusError::new("gba machine prepared static bulk copy load op index exceeded u16"))?;
            let load_instruction_address = run_contract.instruction_address_for_op_index(load_op_index)?;
            let load_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(load_op_index)?;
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
            if total_cycle_count > run_contract.max_cycle_count() {
                return Ok(None);
            }
            game_pak_prefetch_state = load_timing_outcome.game_pak_prefetch_state();
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;

            let store_op_index = load_op_index
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy store op index overflowed"))?;
            let store_instruction_address = run_contract.instruction_address_for_op_index(store_op_index)?;
            let store_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(store_op_index)?;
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
            if total_cycle_count > run_contract.max_cycle_count() {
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

        let source_instruction_count = u16::try_from(executed_instruction_count)
            .map_err(|_| DolrusError::new("gba machine prepared static bulk copy source instruction count exceeded u16"))?;
        self.execute_prepared_bulk_serial_memory_commit(
            EffectGraphPreparedEffectGroupMemberPayloadRef::bulk_memory(u64::from(run_contract.instruction_address()), source_instruction_count),
            prepared_copy.lowered_effect_group_payload(run_contract.instruction_address()),
            prepared_copy.footprints(),
            false,
        )?;
        self.arm7tdmi_register_file
            .write_register(usize::from(prepared_copy.data_register_index()), final_data_value)?;
        for _ in 0..executed_instruction_count {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, run_contract.execution_mode())?;
        }
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), last_instruction_address);

        run_contract.validate_static_exit(self, "prepared static bulk copy")?;

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(executed_instruction_count);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_copy_execution(prepared_copy.transfer_byte_count());
        Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)))
    }
}
