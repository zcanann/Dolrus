use super::exit_contracts::static_prepared_entry_fallthrough_program_counter;
use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_arm7tdmi_instruction_classification::classify_thumb_instruction;
use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_arm7tdmi_instruction_classification::thumb_conditional_branch_target;
use crate::runtime_gba_effect_graph_startup_analysis::{
    THUMB_HIGH_REGISTER_BRANCH_EXCHANGE_BITS, THUMB_HIGH_REGISTER_CLASS_BITS, THUMB_HIGH_REGISTER_CLASS_MASK, THUMB_HIGH_REGISTER_DESTINATION_HIGH_BIT,
    THUMB_HIGH_REGISTER_OPERATION_MASK, THUMB_STORE_MULTIPLE_OPCODE_BITS,
};
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::{
    EffectGraphMemoryEffectKind, EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract, EffectGraphPreparedMemoryEntryKind,
};
use emulation_gba_machine::GbaMachineArm7tdmiPreparedBlockMemoryEntryImport;

const THUMB_SUBTRACT_IMMEDIATE_OPCODE_MASK: u16 = 0xF800;
const THUMB_SUBTRACT_IMMEDIATE_OPCODE_BITS: u16 = 0x3800;
const THUMB_CONDITIONAL_BRANCH_OPCODE_MASK: u16 = 0xF000;
const THUMB_CONDITIONAL_BRANCH_OPCODE_BITS: u16 = 0xD000;
const THUMB_CONDITIONAL_BRANCH_CONDITION_MASK: u16 = 0x0F00;
const THUMB_CONDITIONAL_BRANCH_NE_CONDITION_BITS: u16 = 0x0100;
const THUMB_STORE_LOOP_OP_COUNT: u16 = 2;

pub(super) fn static_thumb_block_transfer_entry_import(
    address: u64,
    opcode: u16,
    terminal_opcode: Option<u16>,
) -> Option<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    if opcode & 0xF000 != 0xC000 && opcode & 0xF600 != 0xB400 {
        return None;
    }
    let instruction = classify_thumb_instruction(address, opcode);
    let shape = instruction.memory_operand_shape();
    let base_register_index = shape.base_register_index()?;
    if !shape.is_known()
        || !thumb_block_transfer_shape_can_import_as_prepared(
            instruction.memory_effect_kind(),
            base_register_index,
            shape.data_register_mask(),
            shape.block_transfer_increments_address(),
            shape.block_transfer_pre_indexes(),
        )
    {
        return None;
    }
    let instruction_address = u32::try_from(address).ok()?;
    let exit_contract = terminal_opcode
        .filter(|opcode_bits| thumb_branch_exchange_opcode_can_import_as_indirect_exit(*opcode_bits))
        .map(|opcode_bits| {
            EffectGraphPreparedExitContract::indirect_branch(
                u64::from(instruction_address) + u64::from(ArmExecutionMode::Thumb.instruction_width_bytes()),
                u32::from(opcode_bits),
            )
        })
        .unwrap_or_else(|| {
            EffectGraphPreparedExitContract::static_fallthrough(static_prepared_entry_fallthrough_program_counter(
                instruction_address,
                ArmExecutionMode::Thumb,
                1,
            ))
        });
    Some(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
        instruction_address,
        ArmExecutionMode::Thumb,
        EffectGraphPreparedMemoryEntryKind::BlockMemory,
        1,
        EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
            instruction.memory_effect_kind(),
            base_register_index,
            shape.data_register_mask(),
            shape.ordered_data_register_slots(),
            shape.access_byte_width(),
            u32::from(shape.access_count()),
            shape.block_transfer_increments_address(),
            shape.block_transfer_pre_indexes(),
            shape.block_transfer_writes_back(),
        ),
        exit_contract,
    ))
}

pub(super) fn static_thumb_store_multiple_loop_entry_import(
    base_address: u64,
    rom_bytes: &[u8],
    byte_offset: usize,
    end_byte_offset: usize,
) -> Option<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    if byte_offset.saturating_add(6) > end_byte_offset || byte_offset.saturating_add(6) > rom_bytes.len() {
        return None;
    }
    let store_opcode = thumb_opcode_bits_at_local_offset(rom_bytes, byte_offset, end_byte_offset)?;
    if store_opcode & 0xF800 != THUMB_STORE_MULTIPLE_OPCODE_BITS {
        return None;
    }
    let subtract_opcode = thumb_opcode_bits_at_local_offset(rom_bytes, byte_offset.saturating_add(2), end_byte_offset)?;
    let branch_opcode = thumb_opcode_bits_at_local_offset(rom_bytes, byte_offset.saturating_add(4), end_byte_offset)?;
    let (loop_register_index, subtract_immediate) = thumb_subtract_immediate_effect(subtract_opcode)?;
    if !thumb_branch_ne_opcode(branch_opcode) {
        return None;
    }

    let instruction_address = u32::try_from(base_address.checked_add(byte_offset as u64)?).ok()?;
    let one_op_import = static_thumb_block_transfer_entry_import(u64::from(instruction_address), store_opcode, None)?;
    let memory_effect_layout = one_op_import.memory_effect_layout();
    if !memory_effect_layout.is_block_effect() || !memory_effect_layout.is_write_effect() {
        return None;
    }
    if u64::from(subtract_immediate) != memory_effect_layout.transfer_byte_count() {
        return None;
    }
    let base_register_index = memory_effect_layout.destination_base_register_index()?;
    if loop_register_index == base_register_index || memory_effect_layout.data_register_mask() & (1u16 << loop_register_index) != 0 {
        return None;
    }

    let branch_instruction_address = base_address.checked_add(byte_offset.checked_add(4)? as u64)?;
    let branch_target_address = thumb_conditional_branch_target(branch_instruction_address, branch_opcode);
    if branch_target_address != u64::from(instruction_address) {
        return None;
    }
    let exit_contract = static_thumb_store_multiple_loop_exit_contract(branch_instruction_address, branch_opcode, branch_target_address)?;
    Some(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
        instruction_address,
        ArmExecutionMode::Thumb,
        EffectGraphPreparedMemoryEntryKind::BlockMemory,
        THUMB_STORE_LOOP_OP_COUNT,
        memory_effect_layout,
        exit_contract,
    ))
}

fn static_thumb_store_multiple_loop_exit_contract(
    branch_instruction_address: u64,
    branch_opcode: u16,
    branch_target_address: u64,
) -> Option<EffectGraphPreparedExitContract> {
    let pipeline_bias = u64::from(ArmExecutionMode::Thumb.instruction_width_bytes()).checked_mul(2)?;
    Some(EffectGraphPreparedExitContract::conditional_branch(
        branch_instruction_address,
        u32::from(branch_opcode),
        branch_instruction_address
            .checked_add(u64::from(ArmExecutionMode::Thumb.instruction_width_bytes()))?
            .checked_add(pipeline_bias)?,
        branch_target_address.checked_add(pipeline_bias)?,
    ))
}

pub(super) fn thumb_opcode_bits_at_local_offset(
    rom_bytes: &[u8],
    byte_offset: usize,
    end_byte_offset: usize,
) -> Option<u16> {
    (byte_offset.saturating_add(2) <= end_byte_offset && byte_offset.saturating_add(2) <= rom_bytes.len())
        .then(|| u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]))
}

pub(super) const fn thumb_branch_exchange_opcode_can_import_as_indirect_exit(opcode_bits: u16) -> bool {
    opcode_bits & THUMB_HIGH_REGISTER_CLASS_MASK == THUMB_HIGH_REGISTER_CLASS_BITS
        && opcode_bits & THUMB_HIGH_REGISTER_OPERATION_MASK == THUMB_HIGH_REGISTER_BRANCH_EXCHANGE_BITS
        && opcode_bits & THUMB_HIGH_REGISTER_DESTINATION_HIGH_BIT == 0
}

fn thumb_block_transfer_shape_can_import_as_prepared(
    effect_kind: EffectGraphMemoryEffectKind,
    base_register_index: u8,
    register_list: u16,
    increment_address: bool,
    pre_index: bool,
) -> bool {
    const LOW_REGISTER_MASK: u16 = 0x00FF;
    const PUSH_REGISTER_MASK: u16 = LOW_REGISTER_MASK | (1u16 << 14);
    const POP_REGISTER_MASK: u16 = LOW_REGISTER_MASK | (1u16 << 15);
    if register_list == 0 {
        return false;
    }
    match effect_kind {
        EffectGraphMemoryEffectKind::BlockRead => {
            if !increment_address || pre_index {
                return false;
            }
            if base_register_index == 13 {
                return register_list & !POP_REGISTER_MASK == 0;
            }
            base_register_index <= 7 && register_list & !LOW_REGISTER_MASK == 0
        }
        EffectGraphMemoryEffectKind::BlockWrite => {
            if base_register_index == 13 {
                return !increment_address && pre_index && register_list & !PUSH_REGISTER_MASK == 0;
            }
            base_register_index <= 7 && increment_address && !pre_index && register_list & !LOW_REGISTER_MASK == 0
        }
        _ => false,
    }
}

const fn thumb_subtract_immediate_effect(opcode_bits: u16) -> Option<(u8, u8)> {
    if opcode_bits & THUMB_SUBTRACT_IMMEDIATE_OPCODE_MASK != THUMB_SUBTRACT_IMMEDIATE_OPCODE_BITS {
        return None;
    }
    Some((((opcode_bits >> 8) & 0x7) as u8, (opcode_bits & 0x00FF) as u8))
}

const fn thumb_branch_ne_opcode(opcode_bits: u16) -> bool {
    opcode_bits & THUMB_CONDITIONAL_BRANCH_OPCODE_MASK == THUMB_CONDITIONAL_BRANCH_OPCODE_BITS
        && opcode_bits & THUMB_CONDITIONAL_BRANCH_CONDITION_MASK == THUMB_CONDITIONAL_BRANCH_NE_CONDITION_BITS
}
