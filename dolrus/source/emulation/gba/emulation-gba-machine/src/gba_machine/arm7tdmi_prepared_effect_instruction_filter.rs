use super::arm7tdmi_decode_cache::{CachedDecodedInstruction, DecodedHandlerKind, DecodedMemoryKind};

pub(in crate::gba_machine) fn prepared_static_register_only_decoded_instruction_is_supported(cached_decoded_instruction: CachedDecodedInstruction) -> bool {
    cached_decoded_instruction.memory_kind == DecodedMemoryKind::RegisterOnly
        && !cached_decoded_instruction
            .flags
            .writes_program_counter_candidate()
        && !cached_decoded_instruction.flags.control_transfer_candidate()
        && !cached_decoded_instruction
            .flags
            .hle_software_interrupt_candidate()
        && !cached_decoded_instruction.flags.slow_path_required()
}

pub(in crate::gba_machine) fn prepared_static_block_memory_decoded_instruction_is_supported(cached_decoded_instruction: CachedDecodedInstruction) -> bool {
    matches!(
        cached_decoded_instruction.handler_kind,
        DecodedHandlerKind::ArmBlockDataTransfer
            | DecodedHandlerKind::ArmHalfwordSignedDataTransfer
            | DecodedHandlerKind::ArmSingleDataTransfer
            | DecodedHandlerKind::ThumbBlockDataTransfer
            | DecodedHandlerKind::ThumbLoadStore
    ) && !cached_decoded_instruction
        .flags
        .writes_program_counter_candidate()
        && !cached_decoded_instruction.flags.control_transfer_candidate()
        && !cached_decoded_instruction
            .flags
            .hle_software_interrupt_candidate()
}
