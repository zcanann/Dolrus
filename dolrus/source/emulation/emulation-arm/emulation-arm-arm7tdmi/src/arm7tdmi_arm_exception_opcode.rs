#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Arm7tdmiArmExceptionOpcode {
    SoftwareInterrupt { immediate: u32 },
    UndefinedInstruction { opcode: u32 },
}

const ARM_COPROCESSOR_CLASS_MASK: u32 = 0x0C00_0000;
const ARM_COPROCESSOR_CLASS_BITS: u32 = 0x0C00_0000;
const ARM_DATA_PROCESSING_CLASS_MASK: u32 = 0x0C00_0000;
const ARM_DATA_PROCESSING_CLASS_BITS: u32 = 0x0000_0000;
const ARM_DATA_PROCESSING_OPERATION_CODE_MASK: u32 = 0x01E0_0000;
const ARM_DATA_PROCESSING_SET_FLAGS_BIT: u32 = 1 << 20;
const ARM_EXTENSION_CLASS_MASK: u32 = 0x0E00_0090;
const ARM_EXTENSION_CLASS_BITS: u32 = 0x0000_0090;
const ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_MASK: u32 = 0x0FBF_0FFF;
const ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_BITS: u32 = 0x010F_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_MASK: u32 = 0x0FB0_0FF0;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_BITS: u32 = 0x0120_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_MASK: u32 = 0x0FB0_0000;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_BITS: u32 = 0x0320_0000;
const ARM_SHORT_MULTIPLY_CLASS_MASK: u32 = 0x0FC0_00F0;
const ARM_SHORT_MULTIPLY_CLASS_BITS: u32 = 0x0000_0090;
const ARM_LONG_MULTIPLY_CLASS_MASK: u32 = 0x0F80_00F0;
const ARM_LONG_MULTIPLY_CLASS_BITS: u32 = 0x0080_0090;
const ARM_SINGLE_DATA_SWAP_CLASS_MASK: u32 = 0x0FB0_0FF0;
const ARM_SINGLE_DATA_SWAP_CLASS_BITS: u32 = 0x0100_0090;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_PRE_INDEX_BIT: u32 = 1 << 24;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_WRITEBACK_BIT: u32 = 1 << 21;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_LOAD_BIT: u32 = 1 << 20;
const ARM_HALFWORD_SIGNED_DATA_TRANSFER_OPCODE_MASK: u32 = 0x0000_0060;
const ARM_SOFTWARE_INTERRUPT_CLASS_MASK: u32 = 0x0F00_0000;
const ARM_SOFTWARE_INTERRUPT_CLASS_BITS: u32 = 0x0F00_0000;
const ARM_SOFTWARE_INTERRUPT_IMMEDIATE_MASK: u32 = 0x00FF_FFFF;
const ARM_HALFWORD_TRANSFER_OPCODE_BITS: u8 = 0b01;
const ARM_SIGNED_BYTE_TRANSFER_OPCODE_BITS: u8 = 0b10;
const ARM_SIGNED_HALFWORD_TRANSFER_OPCODE_BITS: u8 = 0b11;
const ARM_DATA_PROCESSING_TEST_OPERATION_CODE: u8 = 0x8;
const ARM_DATA_PROCESSING_COMPARE_NEGATIVE_OPERATION_CODE: u8 = 0xB;

pub(crate) fn decode_arm7tdmi_arm_exception_opcode(opcode: u32) -> Option<Arm7tdmiArmExceptionOpcode> {
    if opcode & ARM_SOFTWARE_INTERRUPT_CLASS_MASK == ARM_SOFTWARE_INTERRUPT_CLASS_BITS {
        return Some(Arm7tdmiArmExceptionOpcode::SoftwareInterrupt {
            immediate: opcode & ARM_SOFTWARE_INTERRUPT_IMMEDIATE_MASK,
        });
    }

    if opcode & ARM_COPROCESSOR_CLASS_MASK == ARM_COPROCESSOR_CLASS_BITS {
        return Some(Arm7tdmiArmExceptionOpcode::UndefinedInstruction { opcode });
    }

    if is_undefined_arm7tdmi_extension_opcode(opcode) {
        return Some(Arm7tdmiArmExceptionOpcode::UndefinedInstruction { opcode });
    }

    if is_undefined_arm7tdmi_data_processing_opcode(opcode) {
        return Some(Arm7tdmiArmExceptionOpcode::UndefinedInstruction { opcode });
    }

    None
}

fn is_undefined_arm7tdmi_data_processing_opcode(opcode: u32) -> bool {
    if opcode & ARM_DATA_PROCESSING_CLASS_MASK != ARM_DATA_PROCESSING_CLASS_BITS {
        return false;
    }

    if opcode & ARM_EXTENSION_CLASS_MASK == ARM_EXTENSION_CLASS_BITS {
        return false;
    }

    if is_program_status_transfer_opcode(opcode) {
        return false;
    }

    let operation_code = ((opcode & ARM_DATA_PROCESSING_OPERATION_CODE_MASK) >> 21) as u8;
    let set_condition_flags = opcode & ARM_DATA_PROCESSING_SET_FLAGS_BIT != 0;

    (ARM_DATA_PROCESSING_TEST_OPERATION_CODE..=ARM_DATA_PROCESSING_COMPARE_NEGATIVE_OPERATION_CODE).contains(&operation_code) && !set_condition_flags
}

fn is_program_status_transfer_opcode(opcode: u32) -> bool {
    opcode & ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_READ_CLASS_BITS
        || opcode & ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_BITS
        || opcode & ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_WRITE_IMMEDIATE_CLASS_BITS
}

fn is_undefined_arm7tdmi_extension_opcode(opcode: u32) -> bool {
    if opcode & ARM_EXTENSION_CLASS_MASK != ARM_EXTENSION_CLASS_BITS {
        return false;
    }

    !is_short_multiply_opcode(opcode)
        && !is_long_multiply_opcode(opcode)
        && !is_single_data_swap_opcode(opcode)
        && !is_halfword_signed_data_transfer_opcode(opcode)
}

fn is_short_multiply_opcode(opcode: u32) -> bool {
    opcode & ARM_SHORT_MULTIPLY_CLASS_MASK == ARM_SHORT_MULTIPLY_CLASS_BITS
}

fn is_long_multiply_opcode(opcode: u32) -> bool {
    opcode & ARM_LONG_MULTIPLY_CLASS_MASK == ARM_LONG_MULTIPLY_CLASS_BITS
}

fn is_single_data_swap_opcode(opcode: u32) -> bool {
    opcode & ARM_SINGLE_DATA_SWAP_CLASS_MASK == ARM_SINGLE_DATA_SWAP_CLASS_BITS
}

fn is_halfword_signed_data_transfer_opcode(opcode: u32) -> bool {
    let pre_index = opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_PRE_INDEX_BIT != 0;
    let writeback = opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_WRITEBACK_BIT != 0;
    if !pre_index && writeback {
        return false;
    }

    let load = opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_LOAD_BIT != 0;
    let transfer_opcode_bits = ((opcode & ARM_HALFWORD_SIGNED_DATA_TRANSFER_OPCODE_MASK) >> 5) as u8;
    matches!(
        (load, transfer_opcode_bits),
        (_, ARM_HALFWORD_TRANSFER_OPCODE_BITS) | (true, ARM_SIGNED_BYTE_TRANSFER_OPCODE_BITS) | (true, ARM_SIGNED_HALFWORD_TRANSFER_OPCODE_BITS)
    )
}

#[cfg(test)]
mod tests {
    use super::{Arm7tdmiArmExceptionOpcode, decode_arm7tdmi_arm_exception_opcode};

    #[test]
    fn decodes_arm_software_interrupts_and_arm7tdmi_coprocessor_traps() {
        assert_eq!(
            decode_arm7tdmi_arm_exception_opcode(0xEF12_3456),
            Some(Arm7tdmiArmExceptionOpcode::SoftwareInterrupt { immediate: 0x0012_3456 })
        );
        assert_eq!(
            decode_arm7tdmi_arm_exception_opcode(0xEC12_3456),
            Some(Arm7tdmiArmExceptionOpcode::UndefinedInstruction { opcode: 0xEC12_3456 })
        );
        assert_eq!(
            decode_arm7tdmi_arm_exception_opcode(0xEE12_3456),
            Some(Arm7tdmiArmExceptionOpcode::UndefinedInstruction { opcode: 0xEE12_3456 })
        );
    }

    #[test]
    fn decodes_invalid_arm7tdmi_extension_space_opcodes_as_undefined() {
        assert_eq!(
            decode_arm7tdmi_arm_exception_opcode(0xE08C_62FF),
            Some(Arm7tdmiArmExceptionOpcode::UndefinedInstruction { opcode: 0xE08C_62FF })
        );
        assert_eq!(
            decode_arm7tdmi_arm_exception_opcode(0xE185_60D7),
            Some(Arm7tdmiArmExceptionOpcode::UndefinedInstruction { opcode: 0xE185_60D7 })
        );
    }

    #[test]
    fn decodes_reserved_data_processing_test_and_compare_without_flags_as_undefined() {
        assert_eq!(
            decode_arm7tdmi_arm_exception_opcode(0xC10D_C10C),
            Some(Arm7tdmiArmExceptionOpcode::UndefinedInstruction { opcode: 0xC10D_C10C })
        );
        assert_eq!(
            decode_arm7tdmi_arm_exception_opcode(0xE100_0001),
            Some(Arm7tdmiArmExceptionOpcode::UndefinedInstruction { opcode: 0xE100_0001 })
        );
    }

    #[test]
    fn ignores_non_exception_arm_opcodes() {
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xE3A0_0001), None);
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xEA00_0001), None);
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xE113_0004), None);
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xE10F_1000), None);
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xE129_F003), None);
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xE328_F480), None);
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xE000_0092), None);
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xE080_0092), None);
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xE102_1093), None);
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xE19F_07FF), None);
    }
}
