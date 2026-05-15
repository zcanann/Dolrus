use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;
use emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;
use super::arm7tdmi_timing::{GbaMachineArm7tdmiFetchKind, direct_safe_store_materialized_instruction_timing_outcome};
use crate::gba_machine_arm7tdmi_performance_counters::{GbaMachineArm7tdmiPreparedEffectBlockEntryClass, GbaMachineArm7tdmiPreparedEffectBlockFallbackReason};

pub(in crate::gba_machine) enum GbaMachineArm7tdmiPreparedTableInitRunAttempt {
    Executed(GbaMachineArm7tdmiActiveBlockTailRunStep),
    Rejected(GbaMachineArm7tdmiPreparedEffectBlockFallbackReason),
    Declined,
}

impl GbaMachine {
    pub(in crate::gba_machine) fn try_execute_prepared_static_table_init_effect_block_entry_run(
        &mut self,
        run_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
    ) -> Result<GbaMachineArm7tdmiPreparedTableInitRunAttempt, DolrusError> {
        if self.execution_diagnostics_enabled() || run_contract.max_cycle_count() == 0 {
            return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Declined);
        }
        if memory_effect_layout.source_base_register_index().is_some()
            || memory_effect_layout.data_register_index().is_some()
            || memory_effect_layout.ordered_data_register_slots() == 0
            || memory_effect_layout.transfer_count() != u32::from(run_contract.op_count())
        {
            return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Declined);
        }
        let Some(destination_base_register_index) = memory_effect_layout.destination_base_register_index() else {
            return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Declined);
        };
        if destination_base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
            return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Declined);
        }
        let access_width = match memory_effect_layout.access_byte_width() {
            1 => Arm7tdmiMemoryAccessWidth::Byte,
            2 => Arm7tdmiMemoryAccessWidth::Halfword,
            4 => Arm7tdmiMemoryAccessWidth::Word,
            _ => return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Declined),
        };

        if !run_contract.validate_current_execution(self)? {
            return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Rejected(
                GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard,
            ));
        }

        let destination_base_address = self
            .arm7tdmi_register_file
            .read_register(usize::from(destination_base_register_index))?;
        let destination_start_address = destination_base_address.wrapping_add(memory_effect_layout.destination_start_offset());
        if destination_start_address != access_width.aligned_address(destination_start_address) {
            return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Rejected(
                GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard,
            ));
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
                return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Declined);
            };
            if data_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX as u8 {
                return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Declined);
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
                return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Rejected(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::RuntimeGuard,
                ));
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
                return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Rejected(
                    GbaMachineArm7tdmiPreparedEffectBlockFallbackReason::CycleBudget,
                ));
            }
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_instruction_address = Some(instruction_address);
            fetch_kind = GbaMachineArm7tdmiFetchKind::Sequential;
        }

        let Some(last_instruction_address) = last_instruction_address else {
            return Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Declined);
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
            .record_prepared_effect_block_entry_execution_with_class(executed_instruction_count, GbaMachineArm7tdmiPreparedEffectBlockEntryClass::TableInit);
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_payload_table_init_execution(transfer_byte_count);
        Ok(GbaMachineArm7tdmiPreparedTableInitRunAttempt::Executed(
            run_contract.run_step(total_cycle_count, executed_instruction_count),
        ))
    }
}
