use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_arm_arm7tdmi::Arm7tdmiMemory;
use emulation_common_effect_graph_representations::{EffectGraphBulkMemoryPlan, EffectGraphBulkMemoryPlanKind};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_bulk_memory_plan_execution::GbaMachineArm7tdmiBulkMemoryPlanExecutionResult;
use super::arm7tdmi_bulk_memory_plan_guard::GbaMachineArm7tdmiBulkMemoryPlanGuardResult;
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_prepared_bulk_execution::{
    GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract, GbaMachineArm7tdmiPreparedStaticBulkFillRunContract,
    GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract,
};
use super::arm7tdmi_prepared_static_entry_contract::{GbaMachineArm7tdmiPreparedStaticEntryContract, GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract};
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiGamePakPrefetchState, direct_safe_load_materialized_instruction_timing_outcome,
    direct_safe_store_materialized_instruction_timing_outcome,
};
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPreparedEffectBlockEntryClass;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticBulkFillTimingRun {
    timing_cursor: GbaMachineArm7tdmiPreparedStaticBulkFillTimingCursor,
    run_cycle_count: u32,
    last_instruction_address: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticBulkCopyTimingRun {
    timing_cursor: GbaMachineArm7tdmiPreparedStaticBulkFillTimingCursor,
    run_cycle_count: u32,
    last_instruction_address: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticBulkFillTimingCursor {
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    total_cycle_count: u32,
}

impl GbaMachineArm7tdmiPreparedStaticBulkFillTimingCursor {
    pub(in crate::gba_machine) fn from_machine(machine: &GbaMachine) -> Self {
        let fetch_kind = if machine.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        Self {
            fetch_kind,
            game_pak_prefetch_state: machine.arm7tdmi_game_pak_prefetch_state,
            total_cycle_count: 0,
        }
    }

    const fn game_pak_prefetch_state(self) -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
        self.game_pak_prefetch_state
    }
}

impl GbaMachineArm7tdmiPreparedStaticBulkFillTimingRun {
    pub(in crate::gba_machine) const fn timing_cursor(self) -> GbaMachineArm7tdmiPreparedStaticBulkFillTimingCursor {
        self.timing_cursor
    }

    pub(in crate::gba_machine) const fn run_cycle_count(self) -> u32 {
        self.run_cycle_count
    }
}

impl GbaMachineArm7tdmiPreparedStaticBulkCopyTimingRun {
    pub(in crate::gba_machine) const fn timing_cursor(self) -> GbaMachineArm7tdmiPreparedStaticBulkFillTimingCursor {
        self.timing_cursor
    }

    pub(in crate::gba_machine) const fn run_cycle_count(self) -> u32 {
        self.run_cycle_count
    }
}

impl GbaMachine {
    fn try_prepare_prepared_static_bulk_memory_run_after_span_entry_guard(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        bulk_memory_plan: EffectGraphBulkMemoryPlan,
    ) -> Result<Option<GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract>, DolrusError> {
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
                let Some(static_bulk_run_contract) = prepared_fill.try_build_static_run_contract(run_contract) else {
                    return Ok(None);
                };
                Ok(Some(GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract::Fill(static_bulk_run_contract)))
            }
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::PreparedCopy(prepared_copy) => {
                let Some(static_bulk_run_contract) = prepared_copy.try_build_static_run_contract(run_contract) else {
                    return Ok(None);
                };
                Ok(Some(GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract::Copy(static_bulk_run_contract)))
            }
            GbaMachineArm7tdmiBulkMemoryPlanExecutionResult::Fallback => Ok(None),
        }
    }

    pub(in crate::gba_machine) fn try_prepare_prepared_static_bulk_memory_span_member_run_after_span_entry_guard(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract>, DolrusError> {
        if run_contract.memory_entry_kind() != super::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory {
            return Ok(None);
        }
        let bulk_memory_plan = self.static_arm7tdmi_bulk_memory_plan_for_handle(run_contract.prepared_bulk_memory_plan_handle());
        self.try_prepare_prepared_static_bulk_memory_run_after_span_entry_guard(run_contract.entry_contract(), bulk_memory_plan)
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_bulk_memory_plan_handle_run_after_span_entry_guard(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        bulk_memory_plan_handle: ArenaHandle,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if self.execution_diagnostics_enabled() {
            return Ok(None);
        }
        let bulk_memory_plan = self.static_arm7tdmi_bulk_memory_plan_for_handle(bulk_memory_plan_handle);
        let Some(static_bulk_run_contract) = self.try_prepare_prepared_static_bulk_memory_run_after_span_entry_guard(run_contract, bulk_memory_plan)? else {
            return Ok(None);
        };
        self.try_execute_prepared_static_bulk_memory_run_contract(static_bulk_run_contract)
    }

    pub(in crate::gba_machine) fn try_execute_prepared_static_bulk_memory_run_contract(
        &mut self,
        static_bulk_run_contract: GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        match static_bulk_run_contract {
            GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract::Fill(static_bulk_fill_run_contract) => {
                self.try_execute_prepared_static_bulk_fill_execution(static_bulk_fill_run_contract)
            }
            GbaMachineArm7tdmiPreparedStaticBulkMemoryRunContract::Copy(static_bulk_copy_run_contract) => {
                self.try_execute_prepared_static_bulk_copy_execution(static_bulk_copy_run_contract)
            }
        }
    }

    fn try_execute_prepared_static_bulk_fill_execution(
        &mut self,
        static_bulk_run_contract: GbaMachineArm7tdmiPreparedStaticBulkFillRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let run_contract = static_bulk_run_contract.static_contract();
        let prepared_fill = static_bulk_run_contract.prepared_fill();
        let executed_instruction_count = static_bulk_run_contract.executed_instruction_count();

        let Some(timing_run) = self.try_time_prepared_static_bulk_fill_execution(static_bulk_run_contract)? else {
            return Ok(None);
        };

        self.execute_prepared_bulk_serial_memory_commit(
            static_bulk_run_contract.member_payload_ref()?,
            prepared_fill.lowered_effect_group_payload(run_contract.instruction_address()),
            prepared_fill.footprints(),
            false,
        )?;
        for _ in 0..executed_instruction_count {
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, run_contract.execution_mode())?;
        }
        self.arm7tdmi_game_pak_prefetch_state = timing_run.timing_cursor.game_pak_prefetch_state();
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, run_contract.execution_mode(), timing_run.last_instruction_address);

        run_contract.validate_static_exit(self, "prepared static bulk fill")?;

        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BulkFill);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_fill_execution(prepared_fill.transfer_byte_count());
        Ok(Some(run_contract.run_step(timing_run.run_cycle_count, executed_instruction_count)))
    }

    pub(in crate::gba_machine) fn prepared_static_bulk_fill_timing_cursor_from_current_machine(
        &mut self
    ) -> Result<GbaMachineArm7tdmiPreparedStaticBulkFillTimingCursor, DolrusError> {
        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        Ok(GbaMachineArm7tdmiPreparedStaticBulkFillTimingCursor::from_machine(self))
    }

    fn try_time_prepared_static_bulk_fill_execution(
        &mut self,
        static_bulk_run_contract: GbaMachineArm7tdmiPreparedStaticBulkFillRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiPreparedStaticBulkFillTimingRun>, DolrusError> {
        let timing_cursor = self.prepared_static_bulk_fill_timing_cursor_from_current_machine()?;
        self.try_time_prepared_static_bulk_fill_execution_from_cursor(static_bulk_run_contract, timing_cursor)
    }

    pub(in crate::gba_machine) fn try_time_prepared_static_bulk_fill_execution_from_cursor(
        &self,
        static_bulk_run_contract: GbaMachineArm7tdmiPreparedStaticBulkFillRunContract,
        mut timing_cursor: GbaMachineArm7tdmiPreparedStaticBulkFillTimingCursor,
    ) -> Result<Option<GbaMachineArm7tdmiPreparedStaticBulkFillTimingRun>, DolrusError> {
        let run_contract = static_bulk_run_contract.static_contract();
        let prepared_fill = static_bulk_run_contract.prepared_fill();
        let executed_instruction_count = static_bulk_run_contract.executed_instruction_count();
        let initial_cycle_count = timing_cursor.total_cycle_count;

        let timing_surface = self.arm7tdmi_timing_surface;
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
                timing_cursor.fetch_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                instruction_fetch_timing_plan.access_width(),
                data_address,
                prepared_fill.access_width(),
                timing_cursor.game_pak_prefetch_state,
                timing_surface,
            )?;
            if timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared static bulk fill instruction",
                ));
            }
            timing_cursor.total_cycle_count = timing_cursor
                .total_cycle_count
                .checked_add(timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk fill run cycle count overflowed"))?;
            if timing_cursor.total_cycle_count > run_contract.max_cycle_count() {
                return Ok(None);
            }
            timing_cursor.game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(instruction_address);
            timing_cursor.fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };
        let run_cycle_count = timing_cursor
            .total_cycle_count
            .checked_sub(initial_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine prepared static bulk fill timing cursor moved backwards"))?;

        Ok(Some(GbaMachineArm7tdmiPreparedStaticBulkFillTimingRun {
            timing_cursor,
            run_cycle_count,
            last_instruction_address,
        }))
    }

    pub(in crate::gba_machine) fn try_time_prepared_static_bulk_copy_execution_from_cursor(
        &self,
        static_bulk_run_contract: GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract,
        mut timing_cursor: GbaMachineArm7tdmiPreparedStaticBulkFillTimingCursor,
    ) -> Result<Option<GbaMachineArm7tdmiPreparedStaticBulkCopyTimingRun>, DolrusError> {
        let run_contract = static_bulk_run_contract.static_contract();
        let prepared_copy = static_bulk_run_contract.prepared_copy();
        let initial_cycle_count = timing_cursor.total_cycle_count;

        let timing_surface = self.arm7tdmi_timing_surface;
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
                timing_cursor.fetch_kind,
                load_instruction_address,
                load_fetch_timing_plan,
                load_fetch_timing_plan.access_width(),
                source_address,
                prepared_copy.access_width(),
                timing_cursor.game_pak_prefetch_state,
                timing_surface,
            )?;
            if load_timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared static bulk copy load instruction",
                ));
            }
            timing_cursor.total_cycle_count = timing_cursor
                .total_cycle_count
                .checked_add(load_timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy run cycle count overflowed"))?;
            if timing_cursor.total_cycle_count > run_contract.max_cycle_count() {
                return Ok(None);
            }
            timing_cursor.game_pak_prefetch_state = load_timing_outcome.game_pak_prefetch_state();
            timing_cursor.fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;

            let store_op_index = load_op_index
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy store op index overflowed"))?;
            let store_instruction_address = run_contract.instruction_address_for_op_index(store_op_index)?;
            let store_fetch_timing_plan = run_contract.instruction_fetch_timing_plan_for_op_index(store_op_index)?;
            let store_timing_outcome = direct_safe_store_materialized_instruction_timing_outcome(
                timing_cursor.fetch_kind,
                store_instruction_address,
                store_fetch_timing_plan,
                store_fetch_timing_plan.access_width(),
                destination_address,
                prepared_copy.access_width(),
                timing_cursor.game_pak_prefetch_state,
                timing_surface,
            )?;
            if store_timing_outcome.total_cycle_count() == 0 {
                return Err(DolrusError::new(
                    "gba machine ARM7TDMI timing recorded a zero-cycle prepared static bulk copy store instruction",
                ));
            }
            timing_cursor.total_cycle_count = timing_cursor
                .total_cycle_count
                .checked_add(store_timing_outcome.total_cycle_count())
                .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy run cycle count overflowed"))?;
            if timing_cursor.total_cycle_count > run_contract.max_cycle_count() {
                return Ok(None);
            }
            timing_cursor.game_pak_prefetch_state = store_timing_outcome.game_pak_prefetch_state();
            timing_cursor.fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
            last_instruction_address = Some(store_instruction_address);
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(None);
        };
        let run_cycle_count = timing_cursor
            .total_cycle_count
            .checked_sub(initial_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine prepared static bulk copy timing cursor moved backwards"))?;

        Ok(Some(GbaMachineArm7tdmiPreparedStaticBulkCopyTimingRun {
            timing_cursor,
            run_cycle_count,
            last_instruction_address,
        }))
    }

    fn try_execute_prepared_static_bulk_copy_execution(
        &mut self,
        static_bulk_run_contract: GbaMachineArm7tdmiPreparedStaticBulkCopyRunContract,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        let run_contract = static_bulk_run_contract.static_contract();
        let prepared_copy = static_bulk_run_contract.prepared_copy();
        let executed_instruction_count = static_bulk_run_contract.executed_instruction_count();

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

        self.execute_prepared_bulk_serial_memory_commit(
            static_bulk_run_contract.member_payload_ref()?,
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
            .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::BulkCopy);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_copy_execution(prepared_copy.transfer_byte_count());
        Ok(Some(run_contract.run_step(total_cycle_count, executed_instruction_count)))
    }
}
