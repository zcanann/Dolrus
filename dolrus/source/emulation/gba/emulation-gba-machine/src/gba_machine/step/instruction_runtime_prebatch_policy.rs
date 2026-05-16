use super::*;

pub(super) fn instruction_is_runtime_prebatchable_candidate(cached_decoded_instruction: Option<CachedDecodedInstruction>) -> bool {
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return false;
    };
    if decoded_instruction.flags.writes_program_counter_candidate()
        || decoded_instruction.flags.control_transfer_candidate()
        || decoded_instruction.flags.hle_software_interrupt_candidate()
        || decoded_instruction.flags.slow_path_required()
    {
        return false;
    }

    matches!(
        decoded_instruction.handler_kind,
        DecodedHandlerKind::ArmMultiply
            | DecodedHandlerKind::ArmProgramStatusTransfer
            | DecodedHandlerKind::ArmDataProcessingImmediate
            | DecodedHandlerKind::ArmDataProcessingRegister
            | DecodedHandlerKind::ThumbRegisterOperation
            | DecodedHandlerKind::ThumbAddressOperation
            | DecodedHandlerKind::ThumbDataProcessing
    )
}

pub(super) const fn instruction_runtime_quiet_window_allows_prebatching(quiet_window: GbaMachineLocalQuietWindowProof) -> bool {
    quiet_window.cycle_count() > 1
}
