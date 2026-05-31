use super::*;

pub(super) fn instruction_source_is_runtime_prebatchable(
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> bool {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntryAfterCurrentExecutionGuard(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(_) => true,
        GbaMachineArm7tdmiInstructionExecutionSource::Standard
        | GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(_) => instruction_is_runtime_prebatchable_candidate(cached_decoded_instruction),
    }
}

pub(super) fn instruction_source_can_carry_runtime_quiet_window(
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> bool {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntryAfterCurrentExecutionGuard(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(_) => true,
        GbaMachineArm7tdmiInstructionExecutionSource::Standard
        | GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(_) => {
            instruction_is_runtime_prebatchable_candidate(cached_decoded_instruction)
                || instruction_is_branch_runtime_proof_candidate(cached_decoded_instruction)
                || instruction_is_thumb_register_control_transfer_runtime_proof_candidate(cached_decoded_instruction)
        }
    }
}

pub(super) fn instruction_source_is_dma_quiet(
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> bool {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntryAfterCurrentExecutionGuard(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(_) => true,
        GbaMachineArm7tdmiInstructionExecutionSource::Standard
        | GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(_) => instruction_is_runtime_prebatchable_candidate(cached_decoded_instruction),
    }
}

pub(super) fn instruction_is_branch_runtime_proof_candidate(cached_decoded_instruction: Option<CachedDecodedInstruction>) -> bool {
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return false;
    };
    if decoded_instruction.flags.hle_software_interrupt_candidate() || decoded_instruction.flags.slow_path_required() {
        return false;
    }

    matches!(
        decoded_instruction.handler_kind,
        DecodedHandlerKind::ArmBranch | DecodedHandlerKind::ThumbBranch
    )
}

pub(super) fn instruction_is_thumb_register_control_transfer_runtime_proof_candidate(cached_decoded_instruction: Option<CachedDecodedInstruction>) -> bool {
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return false;
    };
    if decoded_instruction.flags.hle_software_interrupt_candidate() || decoded_instruction.flags.slow_path_required() {
        return false;
    }

    decoded_instruction.handler_kind == DecodedHandlerKind::ThumbRegisterOperation && decoded_instruction.flags.writes_program_counter_candidate()
}

pub(super) fn instruction_completes_no_bios_irq_handler_return(instruction_step: &GbaMachineArm7tdmiInstructionStep) -> bool {
    instruction_step.execution_mode() == emulation_arm_core::ArmExecutionMode::Arm
        && instruction_step.instruction_address() == GBA_HLE_IRQ_RETURN_INSTRUCTION_ADDRESS
        && instruction_step.opcode_bits() == GBA_HLE_IRQ_RETURN_OPCODE
}
