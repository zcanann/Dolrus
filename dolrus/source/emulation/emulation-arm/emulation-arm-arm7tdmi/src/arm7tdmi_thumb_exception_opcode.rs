#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Arm7tdmiThumbExceptionOpcode {
    SoftwareInterrupt { immediate: u8 },
    UndefinedInstruction { comment_field: u8 },
}

const THUMB_EXCEPTION_CLASS_MASK: u16 = 0xFF00;
const THUMB_SOFTWARE_INTERRUPT_CLASS_BITS: u16 = 0xDF00;
const THUMB_UNDEFINED_INSTRUCTION_CLASS_BITS: u16 = 0xDE00;
const THUMB_RESERVED_UNDEFINED_INSTRUCTION_CLASS_MASK: u16 = 0xF800;
const THUMB_RESERVED_UNDEFINED_INSTRUCTION_CLASS_BITS: u16 = 0xE800;

pub(crate) fn decode_arm7tdmi_thumb_exception_opcode(opcode: u16) -> Option<Arm7tdmiThumbExceptionOpcode> {
    let low_byte = opcode as u8;

    if opcode & THUMB_RESERVED_UNDEFINED_INSTRUCTION_CLASS_MASK == THUMB_RESERVED_UNDEFINED_INSTRUCTION_CLASS_BITS {
        return Some(Arm7tdmiThumbExceptionOpcode::UndefinedInstruction { comment_field: low_byte });
    }

    match opcode & THUMB_EXCEPTION_CLASS_MASK {
        THUMB_SOFTWARE_INTERRUPT_CLASS_BITS => Some(Arm7tdmiThumbExceptionOpcode::SoftwareInterrupt { immediate: low_byte }),
        THUMB_UNDEFINED_INSTRUCTION_CLASS_BITS => Some(Arm7tdmiThumbExceptionOpcode::UndefinedInstruction { comment_field: low_byte }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Arm7tdmiThumbExceptionOpcode, decode_arm7tdmi_thumb_exception_opcode};

    #[test]
    fn decodes_thumb_software_interrupt_and_undefined_instruction_classes() {
        assert_eq!(
            decode_arm7tdmi_thumb_exception_opcode(0xDFAB),
            Some(Arm7tdmiThumbExceptionOpcode::SoftwareInterrupt { immediate: 0xAB })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_exception_opcode(0xDE34),
            Some(Arm7tdmiThumbExceptionOpcode::UndefinedInstruction { comment_field: 0x34 })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_exception_opcode(0xE825),
            Some(Arm7tdmiThumbExceptionOpcode::UndefinedInstruction { comment_field: 0x25 })
        );
    }

    #[test]
    fn ignores_non_exception_thumb_opcodes() {
        assert_eq!(decode_arm7tdmi_thumb_exception_opcode(0xD001), None);
        assert_eq!(decode_arm7tdmi_thumb_exception_opcode(0xBE00), None);
    }
}
