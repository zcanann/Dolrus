use super::*;
use crate::gba_machine::arm7tdmi_safe_io_store::{
    audio_byte_store_can_execute_in_active_tail, audio_halfword_store_can_execute_in_active_tail, audio_word_store_can_execute_in_active_tail,
    timer_halfword_store_can_execute_in_active_tail, timer_word_store_can_execute_in_active_tail,
};

pub(super) fn instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(
    machine: &GbaMachine,
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> Result<bool, DolrusError> {
    if matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntryAfterCurrentExecutionGuard(_)
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(_)
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(_)
    ) {
        return Ok(false);
    }
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return Ok(false);
    };
    if decoded_instruction.handler_kind != DecodedHandlerKind::ThumbLoadStore {
        return Ok(false);
    }

    let Some((store_address, access_width)) = direct_safe_thumb_load_store_runtime_store_access(machine, decoded_instruction.raw_opcode_bits as u16)? else {
        return Ok(false);
    };
    let aligned_store_address = access_width.aligned_address(store_address);
    if access_width == Arm7tdmiMemoryAccessWidth::Word {
        if audio_word_store_can_execute_in_active_tail(aligned_store_address) {
            return Ok(true);
        }
        if timer_word_store_can_execute_in_active_tail(aligned_store_address) {
            return Ok(true);
        }
        let Some(stored_value) = thumb_load_store_runtime_stored_value(machine, decoded_instruction.raw_opcode_bits as u16)? else {
            return Ok(false);
        };
        if dma_word_setup_store_can_carry_runtime_quiet_window(machine, aligned_store_address, stored_value)? {
            return Ok(true);
        }
        return dma_word_count_control_store_can_carry_runtime_quiet_window(machine, aligned_store_address, stored_value);
    }
    if access_width == Arm7tdmiMemoryAccessWidth::Byte {
        return Ok(audio_byte_store_can_execute_in_active_tail(aligned_store_address));
    }
    if access_width != Arm7tdmiMemoryAccessWidth::Halfword {
        return Ok(false);
    }
    if aligned_store_address == GBA_IO_REGISTER_WAITCNT_ADDRESS {
        return Ok(true);
    }
    if timer_halfword_store_can_execute_in_active_tail(aligned_store_address) {
        return Ok(true);
    }
    if audio_halfword_store_can_execute_in_active_tail(aligned_store_address) {
        return Ok(true);
    }

    let Some(stored_value) = thumb_load_store_runtime_stored_value(machine, decoded_instruction.raw_opcode_bits as u16)? else {
        return Ok(false);
    };
    let stored_halfword = stored_value as u16;
    if interrupt_control_halfword_store_leaves_no_serviceable_pending_irq(machine, aligned_store_address, stored_halfword)? {
        return Ok(true);
    }
    if dma_halfword_setup_store_can_carry_runtime_quiet_window(machine, aligned_store_address, stored_halfword)? {
        return Ok(true);
    }

    dma_halfword_store_can_carry_runtime_quiet_window(machine, aligned_store_address, stored_halfword)
}

pub(super) fn interrupt_control_halfword_store_leaves_no_serviceable_pending_irq(
    machine: &GbaMachine,
    store_address: u32,
    stored_value: u16,
) -> Result<bool, DolrusError> {
    let register_bank = machine.memory_map.io_register_bank()?;
    let mut interrupt_enable = register_bank.interrupt_enable();
    let mut interrupt_request = register_bank.interrupt_request();
    let mut master_interrupt_enable = register_bank.master_interrupt_enable();

    match store_address {
        GBA_IO_REGISTER_IE_ADDRESS => interrupt_enable = stored_value & GBA_IO_INTERRUPT_MASK,
        GBA_IO_REGISTER_IF_ADDRESS => interrupt_request &= !(stored_value & GBA_IO_INTERRUPT_MASK),
        GBA_IO_REGISTER_IME_ADDRESS => master_interrupt_enable = stored_value & GBA_IO_IME_MASK,
        _ => return Ok(false),
    }

    Ok(master_interrupt_enable == 0 || (interrupt_enable & interrupt_request) == 0)
}

pub(super) fn dma_halfword_store_can_carry_runtime_quiet_window(
    machine: &GbaMachine,
    store_address: u32,
    stored_value: u16,
) -> Result<bool, DolrusError> {
    if machine.dma_controller.pending_channel().is_some() {
        return Ok(false);
    }

    let Some(register_offset) = store_address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())
    else {
        return Ok(false);
    };
    let Some((channel_id, register_kind)) = dma_halfword_register_kind(register_offset) else {
        return Ok(false);
    };

    if register_kind != DmaHalfwordRegisterKind::Control {
        return Ok(false);
    }

    let stored_control = GbaDmaControl::new(stored_value).masked_for_channel(channel_id);
    Ok(!stored_control.enabled() || stored_control.timing() == GbaDmaTransferTiming::Immediate)
}

pub(super) fn dma_word_count_control_store_can_carry_runtime_quiet_window(
    machine: &GbaMachine,
    store_address: u32,
    stored_value: u32,
) -> Result<bool, DolrusError> {
    if machine.dma_controller.pending_channel().is_some() {
        return Ok(false);
    }

    let Some(register_offset) = store_address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())
    else {
        return Ok(false);
    };
    let Some(channel_id) = GbaDmaChannelId::ALL
        .iter()
        .copied()
        .find(|channel_id| register_offset == channel_id.transfer_unit_count_register_offset())
    else {
        return Ok(false);
    };

    let stored_control = GbaDmaControl::new((stored_value >> 16) as u16).masked_for_channel(channel_id);
    Ok(!stored_control.enabled() || stored_control.timing() == GbaDmaTransferTiming::Immediate)
}

fn dma_halfword_setup_store_can_carry_runtime_quiet_window(
    machine: &GbaMachine,
    store_address: u32,
    stored_value: u16,
) -> Result<bool, DolrusError> {
    let Some(register_offset) = store_address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())
    else {
        return Ok(false);
    };
    let Some((_, register_kind)) = dma_halfword_register_kind(register_offset) else {
        return Ok(false);
    };
    if register_kind == DmaHalfwordRegisterKind::Control {
        return Ok(false);
    }

    machine.dma_halfword_store_can_execute_in_active_tail(store_address, stored_value)
}

fn dma_word_setup_store_can_carry_runtime_quiet_window(
    machine: &GbaMachine,
    store_address: u32,
    stored_value: u32,
) -> Result<bool, DolrusError> {
    let Some(register_offset) = store_address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())
    else {
        return Ok(false);
    };
    if !GbaDmaChannelId::ALL.iter().copied().any(|channel_id| {
        let (source_low_offset, _) = channel_id.source_register_offsets();
        let (destination_low_offset, _) = channel_id.destination_register_offsets();
        register_offset == source_low_offset || register_offset == destination_low_offset
    }) {
        return Ok(false);
    }

    machine.dma_word_store_can_execute_in_active_tail(store_address, stored_value)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DmaHalfwordRegisterKind {
    Source,
    Destination,
    Count,
    Control,
}

pub(super) fn dma_halfword_register_kind(register_offset: u16) -> Option<(GbaDmaChannelId, DmaHalfwordRegisterKind)> {
    for channel_id in GbaDmaChannelId::ALL {
        let (source_lower_register_offset, source_upper_register_offset) = channel_id.source_register_offsets();
        if register_offset == source_lower_register_offset || register_offset == source_upper_register_offset {
            return Some((channel_id, DmaHalfwordRegisterKind::Source));
        }

        let (destination_lower_register_offset, destination_upper_register_offset) = channel_id.destination_register_offsets();
        if register_offset == destination_lower_register_offset || register_offset == destination_upper_register_offset {
            return Some((channel_id, DmaHalfwordRegisterKind::Destination));
        }

        if register_offset == channel_id.transfer_unit_count_register_offset() {
            return Some((channel_id, DmaHalfwordRegisterKind::Count));
        }
        if register_offset == channel_id.control_register_offset() {
            return Some((channel_id, DmaHalfwordRegisterKind::Control));
        }
    }

    None
}

pub(super) fn direct_safe_thumb_load_store_runtime_store_access(
    machine: &GbaMachine,
    raw_opcode_bits: u16,
) -> Result<Option<(u32, Arm7tdmiMemoryAccessWidth)>, DolrusError> {
    match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index,
            immediate_offset,
            operation,
            ..
        }) => {
            let Some(access_width) = thumb_store_access_width(operation) else {
                return Ok(None);
            };
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(base_register_index)?;
            Ok(Some((base_address.wrapping_add(immediate_offset), access_width)))
        }
        Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            base_register_index,
            offset_register_index,
            operation,
            ..
        }) => {
            let Some(access_width) = thumb_store_access_width(operation) else {
                return Ok(None);
            };
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(base_register_index)?;
            let offset_value = machine
                .arm7tdmi_register_file
                .read_register(offset_register_index)?;
            Ok(Some((base_address.wrapping_add(offset_value), access_width)))
        }
        _ => Ok(None),
    }
}

pub(super) fn thumb_load_store_runtime_stored_value(
    machine: &GbaMachine,
    raw_opcode_bits: u16,
) -> Result<Option<u32>, DolrusError> {
    let data_register_index = match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            data_register_index,
            operation,
            ..
        })
        | Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            data_register_index,
            operation,
            ..
        }) if thumb_store_access_width(operation).is_some() => data_register_index,
        _ => return Ok(None),
    };

    machine
        .arm7tdmi_register_file
        .read_register(data_register_index)
        .map(Some)
}

pub(super) const fn thumb_store_access_width(operation: Arm7tdmiThumbLoadStoreOperation) -> Option<Arm7tdmiMemoryAccessWidth> {
    match operation {
        Arm7tdmiThumbLoadStoreOperation::StoreWord => Some(Arm7tdmiMemoryAccessWidth::Word),
        Arm7tdmiThumbLoadStoreOperation::StoreByte => Some(Arm7tdmiMemoryAccessWidth::Byte),
        Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Some(Arm7tdmiMemoryAccessWidth::Halfword),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub(super) struct GbaMachineArm7tdmiThumbLoadStoreRuntimeFlushDiagnostic {
    pub(super) raw_opcode_bits: u16,
    pub(super) address: Option<u32>,
    pub(super) access_width: Option<Arm7tdmiMemoryAccessWidth>,
    pub(super) stored_value: Option<u32>,
    pub(super) dma_pending: bool,
}

pub(super) fn thumb_load_store_runtime_flush_diagnostic(
    machine: &GbaMachine,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> Result<Option<GbaMachineArm7tdmiThumbLoadStoreRuntimeFlushDiagnostic>, DolrusError> {
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return Ok(None);
    };
    if decoded_instruction.handler_kind != DecodedHandlerKind::ThumbLoadStore {
        return Ok(None);
    }

    let raw_opcode_bits = decoded_instruction.raw_opcode_bits as u16;
    Ok(Some(GbaMachineArm7tdmiThumbLoadStoreRuntimeFlushDiagnostic {
        raw_opcode_bits,
        address: thumb_load_store_runtime_access_address(machine, raw_opcode_bits)?,
        access_width: thumb_load_store_runtime_access_width(raw_opcode_bits),
        stored_value: thumb_load_store_runtime_stored_value(machine, raw_opcode_bits)?,
        dma_pending: machine.dma_controller.pending_channel().is_some(),
    }))
}

pub(super) fn thumb_load_store_runtime_access_width(raw_opcode_bits: u16) -> Option<Arm7tdmiMemoryAccessWidth> {
    match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { .. }) => Some(Arm7tdmiMemoryAccessWidth::Word),
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset { operation, .. }) | Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset { operation, .. }) => {
            match operation {
                Arm7tdmiThumbLoadStoreOperation::LoadWord | Arm7tdmiThumbLoadStoreOperation::StoreWord => Some(Arm7tdmiMemoryAccessWidth::Word),
                Arm7tdmiThumbLoadStoreOperation::LoadByte | Arm7tdmiThumbLoadStoreOperation::LoadSignedByte | Arm7tdmiThumbLoadStoreOperation::StoreByte => {
                    Some(Arm7tdmiMemoryAccessWidth::Byte)
                }
                Arm7tdmiThumbLoadStoreOperation::LoadHalfword
                | Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword
                | Arm7tdmiThumbLoadStoreOperation::StoreHalfword => Some(Arm7tdmiMemoryAccessWidth::Halfword),
            }
        }
        None => None,
    }
}

pub(super) fn thumb_load_store_runtime_access_address(
    machine: &GbaMachine,
    raw_opcode_bits: u16,
) -> Result<Option<u32>, DolrusError> {
    match decode_arm7tdmi_thumb_load_store_opcode(raw_opcode_bits) {
        Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad { immediate_offset, .. }) => {
            let program_counter_value = machine
                .arm7tdmi_register_file
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
            Ok(Some((program_counter_value & 0xFFFF_FFFC).wrapping_add(immediate_offset)))
        }
        Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index,
            immediate_offset,
            ..
        }) => {
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(base_register_index)?;
            Ok(Some(base_address.wrapping_add(immediate_offset)))
        }
        Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            base_register_index,
            offset_register_index,
            ..
        }) => {
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(base_register_index)?;
            let offset_value = machine
                .arm7tdmi_register_file
                .read_register(offset_register_index)?;
            Ok(Some(base_address.wrapping_add(offset_value)))
        }
        None => Ok(None),
    }
}
