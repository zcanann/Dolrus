use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiArmOpcodeExecutionOutcome, Arm7tdmiThumbOpcodeExecutionOutcome};
use emulation_arm_core::{ArmExecutionMode, ArmRegisterFile};
use emulation_arm_interpreter::{
    try_execute_arm_data_processing_immediate_opcode, try_execute_arm_data_processing_register_opcode, try_execute_arm_multiply_opcode,
    try_execute_arm_program_status_transfer_opcode, try_execute_thumb_address_operation_opcode, try_execute_thumb_data_processing_opcode,
    try_execute_thumb_register_operation_opcode,
};

use super::GbaMachine;
use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind, DecodedMemoryKind};
use super::arm7tdmi_execution::{arm_instruction_internal_wait_cycle_count, thumb_instruction_internal_wait_cycle_count, unsupported_opcode_error};
use super::arm7tdmi_instruction_addressing::advance_program_counter_for_sequential_execution;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiGamePakPrefetchState, GbaMachineArm7tdmiInstructionFetchTimingPlan,
    GbaMachineArm7tdmiTimingSurface, register_only_materialized_instruction_timing_outcome,
};
use crate::gba_machine_arm7tdmi_instruction_step::{GbaMachineArm7tdmiInstructionExecutionOutcome, GbaMachineArm7tdmiInstructionStep};

const ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_MASK: u32 = 0x0FBF_0FFF;
const ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_BITS: u32 = 0x010F_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_MASK: u32 = 0x0FB0_0FF0;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_BITS: u32 = 0x0120_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_MASK: u32 = 0x0FB0_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_BITS: u32 = 0x0320_0000;
const ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT: u32 = 1 << 16;
const ARM_PROGRAM_STATUS_TRANSFER_FLAGS_FIELD_BIT: u32 = 1 << 19;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RegisterOnlyCachedArm7tdmiInstructionOutcome {
    cycle_count: u32,
    execution_mode: ArmExecutionMode,
    execution_outcome: GbaMachineArm7tdmiInstructionExecutionOutcome,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    instruction_address: u32,
    opcode_bits: u32,
}

impl RegisterOnlyCachedArm7tdmiInstructionOutcome {
    const fn instruction_step(self) -> GbaMachineArm7tdmiInstructionStep {
        GbaMachineArm7tdmiInstructionStep::new(
            self.cycle_count,
            self.execution_mode,
            self.instruction_address,
            self.opcode_bits,
            self.execution_outcome,
            None,
        )
    }
}

impl GbaMachine {
    pub(in crate::gba_machine) fn execute_next_register_only_cached_arm7tdmi_instruction(
        &mut self,
        cached_decoded_instruction: CachedDecodedInstruction,
        instruction_address: u32,
        instruction_access_region: GbaMachineArm7tdmiAccessRegion,
        execution_mode: ArmExecutionMode,
        maintain_sequential_fetch_queue: bool,
    ) -> Result<GbaMachineArm7tdmiInstructionStep, DolrusError> {
        if !self.arm7tdmi_instruction_runtime_state.is_idle() {
            self.arm7tdmi_instruction_runtime_state.reset();
        }
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        if maintain_sequential_fetch_queue && (fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential || self.arm7tdmi_sequential_fetch_queue.is_empty()) {
            self.arm7tdmi_sequential_fetch_queue
                .prime_prefetched_future_window(&mut self.memory_map, execution_mode, instruction_address);
        }
        self.refresh_arm7tdmi_timing_surface_from_register_bank_if_needed()?;
        let timing_surface = self.arm7tdmi_timing_surface;

        let instruction_outcome = self.execute_register_only_cached_arm7tdmi_instruction_outcome(
            cached_decoded_instruction.raw_opcode_bits,
            cached_decoded_instruction.handler_kind,
            instruction_address,
            GbaMachineArm7tdmiInstructionFetchTimingPlan::new(instruction_access_region, execution_mode),
            execution_mode,
            fetch_kind,
            game_pak_prefetch_state,
            timing_surface,
        )?;
        let instruction_step = instruction_outcome.instruction_step();

        self.arm7tdmi_game_pak_prefetch_state = instruction_outcome.game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if maintain_sequential_fetch_queue {
            self.arm7tdmi_sequential_fetch_queue
                .advance_after_sequential_execution(&mut self.memory_map, instruction_step.execution_mode(), instruction_step.instruction_address());
        }

        Ok(instruction_step)
    }

    fn execute_register_only_cached_arm7tdmi_instruction_outcome(
        &mut self,
        opcode_bits: u32,
        handler_kind: DecodedHandlerKind,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        execution_mode: ArmExecutionMode,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiInstructionOutcome, DolrusError> {
        match execution_mode {
            ArmExecutionMode::Arm => self.execute_register_only_cached_arm_instruction_outcome(
                opcode_bits,
                handler_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                fetch_kind,
                game_pak_prefetch_state,
                timing_surface,
            ),
            ArmExecutionMode::Thumb => self.execute_register_only_cached_thumb_instruction_outcome(
                opcode_bits as u16,
                handler_kind,
                instruction_address,
                instruction_fetch_timing_plan,
                fetch_kind,
                game_pak_prefetch_state,
                timing_surface,
            ),
        }
    }

    fn execute_register_only_cached_arm_instruction_outcome(
        &mut self,
        opcode_bits: u32,
        handler_kind: DecodedHandlerKind,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiInstructionOutcome, DolrusError> {
        let execution_mode = ArmExecutionMode::Arm;
        let register_file = &mut self.arm7tdmi_register_file;
        let wait_cycle_count = arm_instruction_internal_wait_cycle_count(register_file, opcode_bits, Some(handler_kind))?;
        let execution_outcome = execute_register_only_cached_arm_opcode(register_file, opcode_bits, handler_kind)?
            .map(GbaMachineArm7tdmiInstructionExecutionOutcome::Arm)
            .ok_or_else(|| unsupported_opcode_error(execution_mode, instruction_address, opcode_bits))?;

        finish_register_only_cached_arm7tdmi_instruction_outcome(
            register_file,
            opcode_bits,
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
            fetch_kind,
            game_pak_prefetch_state,
            timing_surface,
            wait_cycle_count,
            execution_outcome,
        )
    }

    fn execute_register_only_cached_thumb_instruction_outcome(
        &mut self,
        opcode_bits: u16,
        handler_kind: DecodedHandlerKind,
        instruction_address: u32,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<RegisterOnlyCachedArm7tdmiInstructionOutcome, DolrusError> {
        let execution_mode = ArmExecutionMode::Thumb;
        let register_file = &mut self.arm7tdmi_register_file;
        let wait_cycle_count = thumb_instruction_internal_wait_cycle_count(register_file, opcode_bits, Some(handler_kind))?;
        let execution_outcome = execute_register_only_cached_thumb_opcode(register_file, opcode_bits, handler_kind)?
            .map(GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb)
            .ok_or_else(|| unsupported_opcode_error(execution_mode, instruction_address, u32::from(opcode_bits)))?;

        finish_register_only_cached_arm7tdmi_instruction_outcome(
            register_file,
            u32::from(opcode_bits),
            instruction_address,
            instruction_fetch_timing_plan,
            execution_mode,
            fetch_kind,
            game_pak_prefetch_state,
            timing_surface,
            wait_cycle_count,
            execution_outcome,
        )
    }
}

pub(in crate::gba_machine) fn register_only_cached_entry_is_allowed(cached_decoded_instruction: CachedDecodedInstruction) -> bool {
    if cached_decoded_instruction.memory_kind != DecodedMemoryKind::RegisterOnly
        || cached_decoded_instruction
            .flags
            .writes_program_counter_candidate()
        || cached_decoded_instruction.flags.control_transfer_candidate()
        || cached_decoded_instruction
            .flags
            .hle_software_interrupt_candidate()
        || cached_decoded_instruction.flags.slow_path_required()
    {
        return false;
    }

    matches!(
        cached_decoded_instruction.handler_kind,
        DecodedHandlerKind::ArmMultiply
            | DecodedHandlerKind::ArmProgramStatusTransfer
            | DecodedHandlerKind::ArmDataProcessingImmediate
            | DecodedHandlerKind::ArmDataProcessingRegister
            | DecodedHandlerKind::ThumbRegisterOperation
            | DecodedHandlerKind::ThumbAddressOperation
            | DecodedHandlerKind::ThumbDataProcessing
    ) && (cached_decoded_instruction.handler_kind != DecodedHandlerKind::ArmProgramStatusTransfer
        || arm_program_status_transfer_cached_entry_is_allowed(cached_decoded_instruction.raw_opcode_bits))
}

fn finish_register_only_cached_arm7tdmi_instruction_outcome(
    register_file: &mut ArmRegisterFile,
    opcode_bits: u32,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    execution_mode: ArmExecutionMode,
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    wait_cycle_count: u32,
    execution_outcome: GbaMachineArm7tdmiInstructionExecutionOutcome,
) -> Result<RegisterOnlyCachedArm7tdmiInstructionOutcome, DolrusError> {
    if execution_outcome.writes_program_counter() {
        return Err(DolrusError::new(
            "gba machine register-only cached ARM7TDMI execution unexpectedly wrote the program counter",
        ));
    }
    advance_program_counter_for_sequential_execution(register_file, execution_mode)?;
    let timing_outcome = register_only_materialized_instruction_timing_outcome(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        game_pak_prefetch_state,
        timing_surface,
        wait_cycle_count,
    )?;

    Ok(RegisterOnlyCachedArm7tdmiInstructionOutcome {
        cycle_count: timing_outcome.total_cycle_count(),
        execution_outcome,
        execution_mode,
        game_pak_prefetch_state: timing_outcome.game_pak_prefetch_state(),
        instruction_address,
        opcode_bits,
    })
}

fn execute_register_only_cached_arm_opcode(
    register_file: &mut ArmRegisterFile,
    opcode_bits: u32,
    handler_kind: DecodedHandlerKind,
) -> Result<Option<Arm7tdmiArmOpcodeExecutionOutcome>, DolrusError> {
    match handler_kind {
        DecodedHandlerKind::ArmMultiply => try_execute_arm_multiply_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::Multiply)),
        DecodedHandlerKind::ArmProgramStatusTransfer => try_execute_arm_program_status_transfer_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::ProgramStatusTransfer)),
        DecodedHandlerKind::ArmDataProcessingImmediate => try_execute_arm_data_processing_immediate_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::DataProcessingImmediate)),
        DecodedHandlerKind::ArmDataProcessingRegister => try_execute_arm_data_processing_register_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiArmOpcodeExecutionOutcome::DataProcessingRegister)),
        other_handler_kind => Err(DolrusError::new(format!(
            "gba machine register-only ARM cached execution does not support handler kind {:?}",
            other_handler_kind
        ))),
    }
}

fn execute_register_only_cached_thumb_opcode(
    register_file: &mut ArmRegisterFile,
    opcode_bits: u16,
    handler_kind: DecodedHandlerKind,
) -> Result<Option<Arm7tdmiThumbOpcodeExecutionOutcome>, DolrusError> {
    match handler_kind {
        DecodedHandlerKind::ThumbRegisterOperation => try_execute_thumb_register_operation_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiThumbOpcodeExecutionOutcome::RegisterOperation)),
        DecodedHandlerKind::ThumbAddressOperation => try_execute_thumb_address_operation_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiThumbOpcodeExecutionOutcome::AddressOperation)),
        DecodedHandlerKind::ThumbDataProcessing => try_execute_thumb_data_processing_opcode(register_file, opcode_bits)
            .map(|execution_outcome| execution_outcome.map(Arm7tdmiThumbOpcodeExecutionOutcome::DataProcessing)),
        other_handler_kind => Err(DolrusError::new(format!(
            "gba machine register-only Thumb cached execution does not support handler kind {:?}",
            other_handler_kind
        ))),
    }
}

const fn arm_program_status_transfer_cached_entry_is_allowed(opcode_bits: u32) -> bool {
    opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_BITS
        || arm_program_status_transfer_flag_only_write_cached_entry_is_allowed(opcode_bits)
}

const fn arm_program_status_transfer_flag_only_write_cached_entry_is_allowed(opcode_bits: u32) -> bool {
    let register_write =
        opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_WRITE_ANY_FIELD_REGISTER_CLASS_BITS;
    let immediate_write = opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_BITS;
    (register_write || immediate_write)
        && opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT == 0
        && opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_FLAGS_FIELD_BIT != 0
}
