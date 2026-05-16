use super::*;

pub(super) fn instruction_source_is_runtime_prebatchable(
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    cached_decoded_instruction: Option<CachedDecodedInstruction>,
) -> bool {
    match instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail { .. }
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_) => true,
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
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_) => true,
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
            | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_)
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
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(_) => true,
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
