use super::*;
use crate::gba_machine::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiExecutionBlock, GbaMachineArm7tdmiPreparedMemoryEffectPayload, GbaMachineArm7tdmiPreparedRegisterEffectPayload,
};
use crate::gba_machine::arm7tdmi_safe_io_store::{
    audio_byte_store_can_execute_in_active_tail, audio_halfword_store_can_execute_in_active_tail, audio_word_store_can_execute_in_active_tail,
    timer_halfword_store_can_execute_in_active_tail, timer_word_store_can_execute_in_active_tail,
};

pub(super) fn arm7tdmi_instruction_execution_source_for_current_execution(
    machine: &mut GbaMachine
) -> Result<GbaMachineArm7tdmiInstructionExecutionSource, DolrusError> {
    let standard_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
    if let Some(prepared_source) = prepared_static_instruction_execution_source_for_standard_execution_source(machine, standard_execution_source, true, true) {
        return Ok(prepared_source);
    }

    let Some(active_block_tail_cursor) = machine.active_or_activated_arm7tdmi_block_tail_cursor_for_standard_execution_source(standard_execution_source)?
    else {
        return Ok(GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source));
    };

    Ok(active_block_tail_execution_source_from_cursor(active_block_tail_cursor))
}

pub(super) fn prepared_static_instruction_execution_source_for_current_execution(
    machine: &mut GbaMachine
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    let standard_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
    Ok(prepared_static_instruction_execution_source_for_standard_execution_source(
        machine,
        standard_execution_source,
        true,
        true,
    ))
}

pub(super) fn prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(
    machine: &mut GbaMachine
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    let standard_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
    Ok(prepared_static_instruction_execution_source_for_standard_execution_source(
        machine,
        standard_execution_source,
        false,
        false,
    ))
}

pub(super) fn prepared_static_instruction_execution_source_for_instruction_address(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    record_lookup: bool,
    record_miss: bool,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    prepared_static_instruction_execution_source_for_address_and_mode(machine, instruction_address, execution_mode, record_lookup, record_miss)
}

pub(super) fn record_prepared_static_instruction_execution_source_lookup(
    machine: &mut GbaMachine,
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
) {
    let op_count = match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { remaining_op_count, .. }
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { remaining_op_count, .. } => remaining_op_count,
        _ => 0,
    };
    if op_count == 0 {
        return;
    }
    machine
        .arm7tdmi_performance_counters
        .record_prepared_effect_block_entry_lookup(op_count);
}

fn prepared_static_instruction_execution_source_for_standard_execution_source(
    machine: &mut GbaMachine,
    standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
    record_lookup: bool,
    record_miss: bool,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    prepared_static_instruction_execution_source_for_address_and_mode(
        machine,
        standard_execution_source.instruction_address(),
        standard_execution_source.execution_mode(),
        record_lookup,
        record_miss,
    )
}

fn prepared_static_instruction_execution_source_for_address_and_mode(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    record_lookup: bool,
    record_miss: bool,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    if !instruction_address_can_have_static_prepared_entry(instruction_address) {
        return None;
    }
    if machine.prepared_static_entry_is_runtime_suppressed_for_execution_address(instruction_address, execution_mode) {
        if record_lookup && record_miss {
            machine
                .arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_lookup(0);
        }
        return None;
    }

    let execution_block_handle = machine.execution_block_handle_for_execution_address(instruction_address, execution_mode);
    let execution_block = machine.execution_block_for_execution_block_handle(execution_block_handle);
    let execution_block_prepared_memory_entry = execution_block.prepared_memory_entry();
    let prepared_memory_entry = if execution_block_prepared_memory_entry.op_count() != 0 {
        execution_block_prepared_memory_entry
    } else {
        machine.prepared_memory_entry_for_execution_address(instruction_address, execution_mode)
    };
    let prepared_block_memory_op_count = prepared_memory_entry.op_count();
    if prepared_block_memory_op_count != 0 {
        if record_lookup {
            machine
                .arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_lookup(prepared_block_memory_op_count);
        }
        let prepared_memory_payload = prepared_static_memory_entry_payload(machine, execution_block, instruction_address, execution_mode);
        let static_exit_program_counter = prepared_static_memory_entry_fallthrough_program_counter(
            prepared_memory_payload,
            instruction_address,
            execution_mode,
            prepared_block_memory_op_count,
        );
        return Some(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry {
            instruction_address,
            execution_mode,
            execution_block_handle,
            memory_entry_kind: prepared_memory_entry.kind(),
            remaining_op_count: prepared_block_memory_op_count,
            static_exit_program_counter,
        });
    }

    let prepared_register_payload = prepared_static_register_entry_payload(machine, execution_block, instruction_address, execution_mode);
    let prepared_entry_op_count = prepared_register_payload.op_count();
    if prepared_entry_op_count != 0 {
        if record_lookup {
            machine
                .arm7tdmi_performance_counters
                .record_prepared_effect_block_entry_lookup(prepared_entry_op_count);
        }
        let static_exit_program_counter =
            prepared_static_register_entry_fallthrough_program_counter(prepared_register_payload, instruction_address, execution_mode, prepared_entry_op_count);
        return Some(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry {
            instruction_address,
            execution_mode,
            execution_block_handle,
            remaining_op_count: prepared_entry_op_count,
            static_exit_program_counter,
        });
    }
    if record_lookup && record_miss {
        machine
            .arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_lookup(0);
    }
    None
}

fn prepared_static_register_entry_payload(
    machine: &GbaMachine,
    execution_block: GbaMachineArm7tdmiExecutionBlock,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> GbaMachineArm7tdmiPreparedRegisterEffectPayload {
    let payload = machine.prepared_register_effect_payload_for_payload_handle(execution_block.prepared_register_payload_handle());
    if payload.op_count() != 0 {
        return payload;
    }

    machine.prepared_register_effect_payload_for_execution_address(instruction_address, execution_mode)
}

fn prepared_static_memory_entry_payload(
    machine: &GbaMachine,
    execution_block: GbaMachineArm7tdmiExecutionBlock,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> GbaMachineArm7tdmiPreparedMemoryEffectPayload {
    let payload = machine.prepared_memory_effect_payload_for_payload_handle(execution_block.prepared_memory_payload_handle());
    if payload.op_count() != 0 {
        return payload;
    }

    machine.prepared_memory_effect_payload_for_execution_address(instruction_address, execution_mode)
}

fn prepared_static_register_entry_fallthrough_program_counter(
    payload: GbaMachineArm7tdmiPreparedRegisterEffectPayload,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    op_count: u16,
) -> u32 {
    let fallback = static_fallthrough_program_counter_for_prepared_source(instruction_address, execution_mode, op_count);
    let exit_contract = payload.exit_contract();
    if !exit_contract.is_static_fallthrough() {
        return fallback;
    }
    u32::try_from(exit_contract.fallthrough_program_counter()).unwrap_or(fallback)
}

fn prepared_static_memory_entry_fallthrough_program_counter(
    payload: GbaMachineArm7tdmiPreparedMemoryEffectPayload,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    op_count: u16,
) -> u32 {
    let fallback = static_fallthrough_program_counter_for_prepared_source(instruction_address, execution_mode, op_count);
    let exit_contract = payload.exit_contract();
    if !exit_contract.is_static_fallthrough() {
        return fallback;
    }
    u32::try_from(exit_contract.fallthrough_program_counter()).unwrap_or(fallback)
}

pub(super) fn static_fallthrough_program_counter_for_prepared_source(
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    op_count: u16,
) -> u32 {
    instruction_address.wrapping_add(
        u32::from(op_count)
            .saturating_add(2)
            .saturating_mul(execution_mode.instruction_width_bytes()),
    )
}

const fn instruction_address_can_have_static_prepared_entry(instruction_address: u32) -> bool {
    matches!(instruction_address >> 24, 0x08 | 0x09)
}

pub(super) fn active_block_tail_execution_source_from_cursor(
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor
) -> GbaMachineArm7tdmiInstructionExecutionSource {
    let runtime_safe_tail_op_count = active_block_tail_cursor.remaining_runtime_safe_op_count();
    if runtime_safe_tail_op_count != 0 {
        return GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail {
            cursor: active_block_tail_cursor,
            remaining_op_count: runtime_safe_tail_op_count,
        };
    }

    GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(active_block_tail_cursor)
}

pub(super) fn instruction_source_is_runtime_prebatchable(
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> bool {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { .. }
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { .. } => true,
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
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { .. }
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { .. } => true,
        GbaMachineArm7tdmiInstructionExecutionSource::Standard
        | GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::ActiveBlockTail(_) => {
            instruction_is_runtime_prebatchable_candidate(cached_decoded_instruction)
                || instruction_is_branch_runtime_proof_candidate(cached_decoded_instruction)
                || instruction_is_thumb_register_control_transfer_runtime_proof_candidate(cached_decoded_instruction)
                || instruction_is_read_only_memory_runtime_proof_candidate(cached_decoded_instruction)
        }
    }
}

pub(super) fn instruction_source_can_carry_runtime_quiet_window_with_direct_safe_store(
    machine: &GbaMachine,
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> Result<bool, DolrusError> {
    if matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { .. }
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { .. }
    ) {
        return Ok(false);
    }
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return Ok(false);
    };
    if decoded_instruction.flags.writes_program_counter_candidate()
        || decoded_instruction.flags.control_transfer_candidate()
        || decoded_instruction.flags.hle_software_interrupt_candidate()
        || decoded_instruction.flags.slow_path_required()
    {
        return Ok(false);
    }

    let direct_safe_store_access = match decoded_instruction.handler_kind {
        DecodedHandlerKind::ArmBlockDataTransfer => {
            return instruction_source_can_carry_runtime_quiet_window_with_direct_safe_arm_block_store(machine, decoded_instruction);
        }
        DecodedHandlerKind::ArmHalfwordSignedDataTransfer => direct_safe_arm_halfword_runtime_store_access(machine, decoded_instruction.raw_opcode_bits)?,
        DecodedHandlerKind::ArmSingleDataTransfer => direct_safe_arm_single_runtime_store_access(machine, decoded_instruction.raw_opcode_bits)?,
        DecodedHandlerKind::ThumbBlockDataTransfer => {
            return instruction_source_can_carry_runtime_quiet_window_with_direct_safe_thumb_block_store(machine, decoded_instruction);
        }
        DecodedHandlerKind::ThumbLoadStore => direct_safe_thumb_load_store_runtime_store_access(machine, decoded_instruction.raw_opcode_bits as u16)?,
        _ => None,
    };

    let Some((store_address, access_width)) = direct_safe_store_access else {
        return Ok(false);
    };

    Ok(machine
        .prove_direct_safe_store_region(store_address, access_width)?
        .is_some())
}

pub(super) fn instruction_source_can_carry_runtime_quiet_window_with_direct_safe_arm_block_store(
    machine: &GbaMachine,
    decoded_instruction: CachedDecodedInstruction,
) -> Result<bool, DolrusError> {
    let Some(decoded_block_transfer) = decoded_instruction
        .arm_block_data_transfer_opcode
        .decoded_opcode()
    else {
        return Ok(false);
    };
    if !matches!(decoded_block_transfer.opcode(), Arm7tdmiArmBlockDataTransferOpcode::Store { .. }) {
        return Ok(false);
    }

    Ok(machine
        .prove_direct_safe_arm_block_transfer_plan_for_cached_instruction(decoded_instruction)?
        .is_some())
}

pub(super) fn direct_safe_arm_single_runtime_store_access(
    machine: &GbaMachine,
    raw_opcode_bits: u32,
) -> Result<Option<(u32, Arm7tdmiMemoryAccessWidth)>, DolrusError> {
    if !should_execute_arm_opcode(raw_opcode_bits, machine.arm7tdmi_register_file.program_status_register()) {
        return Ok(None);
    }

    let Some(Arm7tdmiArmSingleDataTransferOpcode::Store {
        base_register_index,
        access_width,
        add_offset,
        pre_index,
        writeback: _,
        offset,
        ..
    }) = decode_arm7tdmi_arm_single_data_transfer_opcode(raw_opcode_bits)
    else {
        return Ok(None);
    };
    if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        return Ok(None);
    }

    let base_address = machine
        .arm7tdmi_register_file
        .read_register(base_register_index)?;
    let offset_value = match offset {
        Arm7tdmiArmSingleDataTransferOffset::Immediate(immediate_offset) => immediate_offset,
        Arm7tdmiArmSingleDataTransferOffset::Register(offset_operand_spec) => {
            evaluate_arm_shifted_register_operand(&machine.arm7tdmi_register_file, offset_operand_spec)?.value
        }
    };
    let indexed_address = if add_offset {
        base_address.wrapping_add(offset_value)
    } else {
        base_address.wrapping_sub(offset_value)
    };

    Ok(Some((if pre_index { indexed_address } else { base_address }, access_width)))
}

pub(super) fn direct_safe_arm_halfword_runtime_store_access(
    machine: &GbaMachine,
    raw_opcode_bits: u32,
) -> Result<Option<(u32, Arm7tdmiMemoryAccessWidth)>, DolrusError> {
    if !should_execute_arm_opcode(raw_opcode_bits, machine.arm7tdmi_register_file.program_status_register()) {
        return Ok(None);
    }

    let Some(Arm7tdmiArmHalfwordSignedDataTransferOpcode::StoreHalfword {
        base_register_index,
        add_offset,
        pre_index,
        writeback: _,
        offset,
        ..
    }) = decode_arm7tdmi_arm_halfword_signed_data_transfer_opcode(raw_opcode_bits)
    else {
        return Ok(None);
    };
    if base_register_index == ARM_PROGRAM_COUNTER_REGISTER_INDEX {
        return Ok(None);
    }

    let base_address = machine
        .arm7tdmi_register_file
        .read_register(base_register_index)?;
    let offset_value = match offset {
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Immediate(immediate_offset) => immediate_offset,
        Arm7tdmiArmHalfwordSignedDataTransferOffset::Register(offset_register_index) => machine
            .arm7tdmi_register_file
            .read_register(offset_register_index)?,
    };
    let indexed_address = if add_offset {
        base_address.wrapping_add(offset_value)
    } else {
        base_address.wrapping_sub(offset_value)
    };

    Ok(Some((
        if pre_index { indexed_address } else { base_address },
        Arm7tdmiMemoryAccessWidth::Halfword,
    )))
}

pub(super) fn instruction_source_can_carry_runtime_quiet_window_with_safe_io_store(
    machine: &GbaMachine,
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> Result<bool, DolrusError> {
    if matches!(
        instruction_source,
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { .. }
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { .. }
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

pub(super) fn instruction_source_can_carry_runtime_quiet_window_with_direct_safe_thumb_block_store(
    machine: &GbaMachine,
    decoded_instruction: CachedDecodedInstruction,
) -> Result<bool, DolrusError> {
    let Some(decoded_block_data_transfer_opcode) = decoded_instruction
        .thumb_block_data_transfer_opcode
        .decoded_opcode()
    else {
        return Ok(false);
    };

    let Some(start_address) = direct_safe_thumb_block_store_runtime_start_address(machine, decoded_block_data_transfer_opcode.opcode())? else {
        return Ok(false);
    };
    let register_walk_plan = decoded_block_data_transfer_opcode.register_walk_plan();
    for transfer_number in 0..register_walk_plan.register_count() {
        let Some(transfer_address) = checked_thumb_block_store_runtime_word_address(start_address, transfer_number) else {
            return Ok(false);
        };
        if machine
            .prove_direct_safe_store_region(transfer_address, Arm7tdmiMemoryAccessWidth::Word)?
            .is_none()
        {
            return Ok(false);
        }
    }

    Ok(true)
}

pub(super) fn direct_safe_thumb_block_store_runtime_start_address(
    machine: &GbaMachine,
    opcode: Arm7tdmiThumbBlockDataTransferOpcode,
) -> Result<Option<u32>, DolrusError> {
    match opcode {
        Arm7tdmiThumbBlockDataTransferOpcode::Store {
            base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
            register_list,
            increment_address: false,
            pre_index: true,
        } => {
            if register_list == 0 {
                return Ok(None);
            }
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
            if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
                return Ok(None);
            }
            Ok(Some(base_address.wrapping_sub(
                u32::from(register_list.count_ones()) * Arm7tdmiMemoryAccessWidth::Word.byte_count(),
            )))
        }
        Arm7tdmiThumbBlockDataTransferOpcode::Store {
            base_register_index,
            register_list,
            increment_address: true,
            pre_index: false,
        } => {
            if register_list == 0 {
                return Ok(None);
            }
            let base_address = machine
                .arm7tdmi_register_file
                .read_register(base_register_index)?;
            if base_address != Arm7tdmiMemoryAccessWidth::Word.aligned_address(base_address) {
                return Ok(None);
            }
            Ok(Some(base_address))
        }
        _ => Ok(None),
    }
}

pub(super) fn checked_thumb_block_store_runtime_word_address(
    start_address: u32,
    transfer_number: u8,
) -> Option<u32> {
    start_address.checked_add(u32::from(transfer_number).checked_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())?)
}

pub(super) fn instruction_source_is_dma_quiet(
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> bool {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticRegisterBlockEntry { .. } => true,
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockMemoryEntry { .. } => true,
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

pub(super) fn instruction_is_read_only_memory_runtime_proof_candidate(cached_decoded_instruction: Option<CachedDecodedInstruction>) -> bool {
    let Some(decoded_instruction) = cached_decoded_instruction else {
        return false;
    };
    if decoded_instruction.flags.hle_software_interrupt_candidate()
        || decoded_instruction.flags.slow_path_required()
        || decoded_instruction.flags.writes_program_counter_candidate()
    {
        return false;
    }

    decoded_instruction
        .flags
        .read_only_memory_runtime_proof_candidate()
}

pub(super) fn instruction_completes_no_bios_irq_handler_return(instruction_step: &GbaMachineArm7tdmiInstructionStep) -> bool {
    instruction_step.execution_mode() == emulation_arm_core::ArmExecutionMode::Arm
        && instruction_step.instruction_address() == GBA_HLE_IRQ_RETURN_INSTRUCTION_ADDRESS
        && instruction_step.opcode_bits() == GBA_HLE_IRQ_RETURN_OPCODE
}
