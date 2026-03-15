use emulation_arm_core::ArmRegisterFile;

use super::arm_opcode_condition::arm_condition_passed;

const ARM_DATA_PROCESSING_REGISTER_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_DATA_PROCESSING_REGISTER_CLASS_BITS: u32 = 0x0000_0000;
const ARM_DATA_PROCESSING_OPERATION_CODE_MASK: u32 = 0x01E0_0000;
const ARM_DATA_PROCESSING_SET_FLAGS_BIT: u32 = 1 << 20;
const ARM_SHIFT_BY_REGISTER_BIT: u32 = 1 << 4;
const ARM_REGISTER_SHIFT_RESERVED_BIT: u32 = 1 << 7;

const THUMB_REGISTER_ALU_CLASS_MASK: u16 = 0xFC00;
const THUMB_REGISTER_ALU_CLASS_BITS: u16 = 0x4000;
const THUMB_REGISTER_ALU_OPERATION_MASK: u16 = 0x03C0;

pub(crate) fn arm_instruction_register_shift_wait_cycle_count(
    register_file: &ArmRegisterFile,
    opcode: u32,
) -> Option<u32> {
    if !arm_condition_passed(register_file, opcode) || !is_supported_arm_register_shift_data_processing_opcode(opcode) {
        return None;
    }

    Some(1)
}

pub(crate) fn thumb_instruction_register_shift_wait_cycle_count(opcode: u16) -> Option<u32> {
    if !is_thumb_register_shift_alu_opcode(opcode) {
        return None;
    }

    Some(1)
}

const fn is_supported_arm_register_shift_data_processing_opcode(opcode: u32) -> bool {
    if opcode & ARM_DATA_PROCESSING_REGISTER_CLASS_MASK != ARM_DATA_PROCESSING_REGISTER_CLASS_BITS
        || opcode & ARM_SHIFT_BY_REGISTER_BIT == 0
        || opcode & ARM_REGISTER_SHIFT_RESERVED_BIT != 0
    {
        return false;
    }

    let operation_code = ((opcode & ARM_DATA_PROCESSING_OPERATION_CODE_MASK) >> 21) as u8;
    if matches!(operation_code, 0x0..=0x7 | 0xC..=0xF) {
        return true;
    }

    matches!(operation_code, 0x8..=0xB) && opcode & ARM_DATA_PROCESSING_SET_FLAGS_BIT != 0
}

const fn is_thumb_register_shift_alu_opcode(opcode: u16) -> bool {
    opcode & THUMB_REGISTER_ALU_CLASS_MASK == THUMB_REGISTER_ALU_CLASS_BITS
        && matches!(((opcode & THUMB_REGISTER_ALU_OPERATION_MASK) >> 6) as u8, 0x2..=0x4 | 0x7)
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmRegisterFile;

    use super::{arm_instruction_register_shift_wait_cycle_count, thumb_instruction_register_shift_wait_cycle_count};

    #[test]
    fn arm_register_shift_wait_cycles_only_apply_to_supported_register_shift_data_processing_opcodes() {
        let register_file = ArmRegisterFile::default();

        assert_eq!(arm_instruction_register_shift_wait_cycle_count(&register_file, 0xE1A0_1210), Some(1));
        assert_eq!(arm_instruction_register_shift_wait_cycle_count(&register_file, 0xE1A0_1002), None);
        assert_eq!(arm_instruction_register_shift_wait_cycle_count(&register_file, 0xE121_1210), None);
    }

    #[test]
    fn arm_register_shift_wait_cycles_respect_failed_conditions() {
        let mut register_file = ArmRegisterFile::default();
        let mut program_status_register = register_file.program_status_register();
        program_status_register.set_zero(true);
        register_file.apply_cpsr(program_status_register).unwrap();

        assert_eq!(arm_instruction_register_shift_wait_cycle_count(&register_file, 0x11A0_1210), None);
    }

    #[test]
    fn thumb_register_shift_wait_cycles_only_apply_to_register_shift_alu_opcodes() {
        assert_eq!(thumb_instruction_register_shift_wait_cycle_count(0x4091), Some(1));
        assert_eq!(thumb_instruction_register_shift_wait_cycle_count(0x40D1), Some(1));
        assert_eq!(thumb_instruction_register_shift_wait_cycle_count(0x4111), Some(1));
        assert_eq!(thumb_instruction_register_shift_wait_cycle_count(0x41D1), Some(1));
        assert_eq!(thumb_instruction_register_shift_wait_cycle_count(0x4351), None);
        assert_eq!(thumb_instruction_register_shift_wait_cycle_count(0x21AB), None);
    }
}
