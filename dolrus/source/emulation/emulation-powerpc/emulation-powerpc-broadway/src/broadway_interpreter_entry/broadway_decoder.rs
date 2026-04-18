use common_errors::DolrusError;

use crate::BroadwayExecutionState;

pub(super) const POWERPC_PRIMARY_OPCODE_COMPARE_LOGICAL_IMMEDIATE: u32 = 10;
pub(super) const POWERPC_PRIMARY_OPCODE_COMPARE_IMMEDIATE: u32 = 11;
pub(super) const POWERPC_PRIMARY_OPCODE_ADDI: u32 = 14;
pub(super) const POWERPC_PRIMARY_OPCODE_ADDIS: u32 = 15;
pub(super) const POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_IMMEDIATE: u32 = 16;
pub(super) const POWERPC_PRIMARY_OPCODE_SYSTEM_CALL: u32 = 17;
pub(super) const POWERPC_PRIMARY_OPCODE_BRANCH_IMMEDIATE: u32 = 18;
pub(super) const POWERPC_PRIMARY_OPCODE_BRANCH_CONDITIONAL_TO_REGISTER: u32 = 19;
pub(super) const POWERPC_PRIMARY_OPCODE_ORI: u32 = 24;
pub(super) const POWERPC_PRIMARY_OPCODE_ORIS: u32 = 25;
pub(super) const POWERPC_PRIMARY_OPCODE_EXTENDED: u32 = 31;
pub(super) const POWERPC_PRIMARY_OPCODE_LWZ: u32 = 32;
pub(super) const POWERPC_PRIMARY_OPCODE_LWZU: u32 = 33;
pub(super) const POWERPC_PRIMARY_OPCODE_LBZ: u32 = 34;
pub(super) const POWERPC_PRIMARY_OPCODE_LBZU: u32 = 35;
pub(super) const POWERPC_PRIMARY_OPCODE_STW: u32 = 36;
pub(super) const POWERPC_PRIMARY_OPCODE_STWU: u32 = 37;
pub(super) const POWERPC_PRIMARY_OPCODE_STB: u32 = 38;
pub(super) const POWERPC_PRIMARY_OPCODE_STBU: u32 = 39;
pub(super) const POWERPC_PRIMARY_OPCODE_LHZ: u32 = 40;
pub(super) const POWERPC_PRIMARY_OPCODE_LHZU: u32 = 41;
pub(super) const POWERPC_PRIMARY_OPCODE_STH: u32 = 44;
pub(super) const POWERPC_PRIMARY_OPCODE_STHU: u32 = 45;
pub(super) const POWERPC_BRANCH_CONDITIONAL_TO_LINK_SECONDARY_OPCODE: u32 = 16;
pub(super) const POWERPC_BRANCH_CONDITIONAL_TO_COUNT_SECONDARY_OPCODE: u32 = 528;
pub(super) const POWERPC_RETURN_FROM_INTERRUPT_SECONDARY_OPCODE: u32 = 50;
pub(super) const POWERPC_ISYNC_SECONDARY_OPCODE: u32 = 150;
pub(super) const POWERPC_CONDITION_REGISTER_NOR_SECONDARY_OPCODE: u32 = 33;
pub(super) const POWERPC_MOVE_CONDITION_REGISTER_FIELD_SECONDARY_OPCODE: u32 = 0;
pub(super) const POWERPC_CONDITION_REGISTER_AND_COMPLEMENT_SECONDARY_OPCODE: u32 = 129;
pub(super) const POWERPC_CONDITION_REGISTER_XOR_SECONDARY_OPCODE: u32 = 193;
pub(super) const POWERPC_CONDITION_REGISTER_NAND_SECONDARY_OPCODE: u32 = 225;
pub(super) const POWERPC_CONDITION_REGISTER_AND_SECONDARY_OPCODE: u32 = 257;
pub(super) const POWERPC_CONDITION_REGISTER_EQUIVALENT_SECONDARY_OPCODE: u32 = 289;
pub(super) const POWERPC_CONDITION_REGISTER_OR_COMPLEMENT_SECONDARY_OPCODE: u32 = 417;
pub(super) const POWERPC_CONDITION_REGISTER_OR_SECONDARY_OPCODE: u32 = 449;
pub(super) const POWERPC_MOVE_FROM_CONDITION_REGISTER_SECONDARY_OPCODE: u32 = 19;
pub(super) const POWERPC_MOVE_TO_CONDITION_REGISTER_FIELDS_SECONDARY_OPCODE: u32 = 144;
pub(super) const POWERPC_COMPARE_SECONDARY_OPCODE: u32 = 0;
pub(super) const POWERPC_COMPARE_LOGICAL_SECONDARY_OPCODE: u32 = 32;
pub(super) const POWERPC_MOVE_FROM_MACHINE_STATE_REGISTER_SECONDARY_OPCODE: u32 = 83;
pub(super) const POWERPC_MOVE_FROM_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE: u32 = 339;
pub(super) const POWERPC_MOVE_TO_SEGMENT_REGISTER_SECONDARY_OPCODE: u32 = 210;
pub(super) const POWERPC_MOVE_TO_SEGMENT_REGISTER_INDEXED_SECONDARY_OPCODE: u32 = 242;
pub(super) const POWERPC_MOVE_TO_CONDITION_REGISTER_FROM_FIXED_POINT_EXCEPTION_REGISTER_SECONDARY_OPCODE: u32 = 512;
pub(super) const POWERPC_MOVE_FROM_SEGMENT_REGISTER_SECONDARY_OPCODE: u32 = 595;
pub(super) const POWERPC_OR_SECONDARY_OPCODE: u32 = 444;
pub(super) const POWERPC_MOVE_FROM_SEGMENT_REGISTER_INDEXED_SECONDARY_OPCODE: u32 = 659;
pub(super) const POWERPC_MOVE_TO_MACHINE_STATE_REGISTER_SECONDARY_OPCODE: u32 = 146;
pub(super) const POWERPC_SYNC_SECONDARY_OPCODE: u32 = 598;
pub(super) const POWERPC_MOVE_TO_SPECIAL_PURPOSE_REGISTER_SECONDARY_OPCODE: u32 = 467;
pub(super) const POWERPC_EIEIO_SECONDARY_OPCODE: u32 = 854;

pub(super) fn decode_destination_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 21) & 0x1F) as usize
}

pub(super) fn decode_target_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 21) & 0x1F) as usize
}

pub(super) fn decode_source_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 21) & 0x1F) as usize
}

pub(super) fn decode_condition_register_field_mask(instruction_word: u32) -> u8 {
    ((instruction_word >> 12) & 0xFF) as u8
}

pub(super) fn decode_destination_condition_register_bit_index(instruction_word: u32) -> usize {
    ((instruction_word >> 21) & 0x1F) as usize
}

pub(super) fn decode_base_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 16) & 0x1F) as usize
}

pub(super) fn decode_special_purpose_register_index(instruction_word: u32) -> u32 {
    (((instruction_word >> 11) & 0x1F) << 5) | ((instruction_word >> 16) & 0x1F)
}

pub(super) fn decode_segment_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 16) & 0xF) as usize
}

pub(super) fn decode_secondary_source_register_index(instruction_word: u32) -> usize {
    ((instruction_word >> 11) & 0x1F) as usize
}

pub(super) fn decode_update_base_register_index(
    instruction_word: u32,
    current_instruction_address: u32,
    full_instruction_word: u32,
) -> Result<usize, DolrusError> {
    let base_register_index = decode_base_register_index(instruction_word);
    if base_register_index == 0 {
        return Err(DolrusError::new(format!(
            "broadway interpreter cannot execute update-form load/store opcode 0x{full_instruction_word:08X} at 0x{current_instruction_address:08X} because r0 cannot be used as the update base register"
        )));
    }

    Ok(base_register_index)
}

pub(super) fn decode_signed_immediate(instruction_word: u32) -> i32 {
    (instruction_word as i16) as i32
}

pub(super) fn decode_unsigned_immediate(instruction_word: u32) -> u32 {
    instruction_word & 0xFFFF
}

pub(super) fn decode_condition_register_field_index(instruction_word: u32) -> usize {
    ((instruction_word >> 23) & 0x7) as usize
}

pub(super) fn decode_source_condition_register_field_index(instruction_word: u32) -> usize {
    ((instruction_word >> 18) & 0x7) as usize
}

pub(super) fn decode_left_source_condition_register_bit_index(instruction_word: u32) -> usize {
    ((instruction_word >> 16) & 0x1F) as usize
}

pub(super) fn decode_right_source_condition_register_bit_index(instruction_word: u32) -> usize {
    ((instruction_word >> 11) & 0x1F) as usize
}

pub(super) fn decode_compare_word_length_is_64_bit(instruction_word: u32) -> bool {
    ((instruction_word >> 21) & 1) != 0
}

pub(super) fn decode_effective_address(
    execution_state: &BroadwayExecutionState,
    instruction_word: u32,
) -> Result<u32, DolrusError> {
    let base_register_index = decode_base_register_index(instruction_word);
    let base_register_value = if base_register_index == 0 {
        0
    } else {
        execution_state.general_purpose_register(base_register_index)?
    };

    Ok(base_register_value.wrapping_add_signed(decode_signed_immediate(instruction_word)))
}

pub(super) fn decode_branch_immediate_offset(instruction_word: u32) -> i32 {
    ((instruction_word & 0x03FF_FFFC) as i32) << 6 >> 6
}

pub(super) fn decode_branch_condition_bit_index(instruction_word: u32) -> usize {
    ((instruction_word >> 16) & 0x1F) as usize
}

pub(super) fn decode_branch_options(instruction_word: u32) -> u32 {
    (instruction_word >> 21) & 0x1F
}

pub(super) fn decode_branch_conditional_offset(instruction_word: u32) -> i32 {
    ((instruction_word & 0x0000_FFFC) as i32) << 16 >> 16
}
