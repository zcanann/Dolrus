use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_effect_block::{GbaMachineArm7tdmiPreparedRegisterEffectOp, GbaMachineArm7tdmiPreparedRegisterEffectPayload};
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionFetchTimingPlan,
    register_only_materialized_instruction_timing_outcome,
};

impl GbaMachine {
    pub(super) fn try_execute_prepared_static_register_payload_effect_block_entry_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        prepared_register_run_op_count: u16,
        static_exit_program_counter: u32,
        payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    ) -> Result<Option<GbaMachineArm7tdmiActiveBlockTailRunStep>, DolrusError> {
        if max_cycle_count == 0
            || execution_mode != ArmExecutionMode::Thumb
            || payload.op_count() == 0
            || payload.op_count() != prepared_register_run_op_count
            || self.execution_diagnostics_enabled()
        {
            return Ok(None);
        }

        let standard_execution_source = self.standard_arm7tdmi_execution_source_for_current_execution()?;
        if standard_execution_source.instruction_address() != instruction_address || standard_execution_source.execution_mode() != execution_mode {
            return Ok(None);
        }

        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let mut game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let mut total_cycle_count = 0u32;
        let mut last_instruction_address = instruction_address;

        for op_offset in 0..usize::from(payload.op_count()) {
            let op = payload.op(op_offset);
            if matches!(op, GbaMachineArm7tdmiPreparedRegisterEffectOp::None) {
                return Ok(None);
            }
            let current_instruction_address = instruction_address.wrapping_add((op_offset as u32).saturating_mul(execution_mode.instruction_width_bytes()));
            match op {
                GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbAddressOperation(effect) => {
                    effect.apply(&mut self.arm7tdmi_register_file)?;
                }
                GbaMachineArm7tdmiPreparedRegisterEffectOp::ThumbDataProcessing(effect) => {
                    effect.apply(&mut self.arm7tdmi_register_file)?;
                }
                GbaMachineArm7tdmiPreparedRegisterEffectOp::None => return Ok(None),
            }
            advance_program_counter_for_sequential_execution(&mut self.arm7tdmi_register_file, execution_mode)?;

            let instruction_fetch_timing_plan =
                GbaMachineArm7tdmiInstructionFetchTimingPlan::new(GbaMachineArm7tdmiAccessRegion::from_address(current_instruction_address), execution_mode);
            let timing_outcome = register_only_materialized_instruction_timing_outcome(
                if op_offset == 0 {
                    fetch_kind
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
                    "gba machine prepared static Thumb register payload recorded a zero-cycle instruction",
                ));
            }
            total_cycle_count = total_cycle_count
                .checked_add(instruction_cycle_count)
                .ok_or_else(|| DolrusError::new("gba machine prepared static Thumb register payload cycle count overflowed"))?;
            game_pak_prefetch_state = timing_outcome.game_pak_prefetch_state();
            last_instruction_address = current_instruction_address;
        }

        let actual_exit_address = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine prepared static Thumb register payload exited at {actual_exit_address:08X} instead of static exit {static_exit_program_counter:08X}"
            )));
        }

        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        self.arm7tdmi_sequential_fetch_queue
            .prime_prefetched_future_window(&mut self.memory_map, execution_mode, last_instruction_address);
        #[cfg(test)]
        {
            self.arm7tdmi_prepared_register_payload_execution_count = self
                .arm7tdmi_prepared_register_payload_execution_count
                .saturating_add(1);
        }
        self.arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_execution(u32::from(payload.op_count()));

        Ok(Some(GbaMachineArm7tdmiActiveBlockTailRunStep::new(
            total_cycle_count,
            u32::from(payload.op_count()),
            None,
        )))
    }
}
