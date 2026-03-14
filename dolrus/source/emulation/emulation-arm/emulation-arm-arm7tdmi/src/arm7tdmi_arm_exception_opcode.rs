#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Arm7tdmiArmExceptionOpcode {
    SoftwareInterrupt { immediate: u32 },
    UndefinedInstruction { opcode: u32 },
}

const ARM_COPROCESSOR_CLASS_MASK: u32 = 0x0C00_0000;
const ARM_COPROCESSOR_CLASS_BITS: u32 = 0x0C00_0000;
const ARM_SOFTWARE_INTERRUPT_CLASS_MASK: u32 = 0x0F00_0000;
const ARM_SOFTWARE_INTERRUPT_CLASS_BITS: u32 = 0x0F00_0000;
const ARM_SOFTWARE_INTERRUPT_IMMEDIATE_MASK: u32 = 0x00FF_FFFF;

pub(crate) fn decode_arm7tdmi_arm_exception_opcode(opcode: u32) -> Option<Arm7tdmiArmExceptionOpcode> {
    if opcode & ARM_SOFTWARE_INTERRUPT_CLASS_MASK == ARM_SOFTWARE_INTERRUPT_CLASS_BITS {
        return Some(Arm7tdmiArmExceptionOpcode::SoftwareInterrupt {
            immediate: opcode & ARM_SOFTWARE_INTERRUPT_IMMEDIATE_MASK,
        });
    }

    if opcode & ARM_COPROCESSOR_CLASS_MASK == ARM_COPROCESSOR_CLASS_BITS {
        return Some(Arm7tdmiArmExceptionOpcode::UndefinedInstruction { opcode });
    }

    None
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
    fn ignores_non_exception_arm_opcodes() {
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xE3A0_0001), None);
        assert_eq!(decode_arm7tdmi_arm_exception_opcode(0xEA00_0001), None);
    }
}
