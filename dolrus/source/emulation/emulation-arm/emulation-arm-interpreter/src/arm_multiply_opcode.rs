const ARM_MULTIPLY_CLASS_MASK: u32 = 0x0FC0_00F0;
const ARM_MULTIPLY_CLASS_BITS: u32 = 0x0000_0090;
const ARM_MULTIPLY_ACCUMULATE_BIT: u32 = 1 << 21;
const ARM_MULTIPLY_SET_FLAGS_BIT: u32 = 1 << 20;
const ARM_MULTIPLY_DESTINATION_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_MULTIPLY_ACCUMULATOR_REGISTER_MASK: u32 = 0x0000_F000;
const ARM_MULTIPLY_MULTIPLIER_REGISTER_MASK: u32 = 0x0000_0F00;
const ARM_MULTIPLY_MULTIPLICAND_REGISTER_MASK: u32 = 0x0000_000F;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArmMultiplyOpcode {
    Multiply {
        set_condition_flags: bool,
        destination_register_index: usize,
        multiplier_register_index: usize,
        multiplicand_register_index: usize,
    },
    MultiplyAccumulate {
        set_condition_flags: bool,
        destination_register_index: usize,
        accumulator_register_index: usize,
        multiplier_register_index: usize,
        multiplicand_register_index: usize,
    },
}

pub(crate) fn decode_arm_multiply_opcode(opcode: u32) -> Option<ArmMultiplyOpcode> {
    if opcode & ARM_MULTIPLY_CLASS_MASK != ARM_MULTIPLY_CLASS_BITS {
        return None;
    }

    let set_condition_flags = opcode & ARM_MULTIPLY_SET_FLAGS_BIT != 0;
    let destination_register_index = ((opcode & ARM_MULTIPLY_DESTINATION_REGISTER_MASK) >> 16) as usize;
    let accumulator_register_index = ((opcode & ARM_MULTIPLY_ACCUMULATOR_REGISTER_MASK) >> 12) as usize;
    let multiplier_register_index = ((opcode & ARM_MULTIPLY_MULTIPLIER_REGISTER_MASK) >> 8) as usize;
    let multiplicand_register_index = (opcode & ARM_MULTIPLY_MULTIPLICAND_REGISTER_MASK) as usize;

    if opcode & ARM_MULTIPLY_ACCUMULATE_BIT == 0 {
        return Some(ArmMultiplyOpcode::Multiply {
            set_condition_flags,
            destination_register_index,
            multiplier_register_index,
            multiplicand_register_index,
        });
    }

    Some(ArmMultiplyOpcode::MultiplyAccumulate {
        set_condition_flags,
        destination_register_index,
        accumulator_register_index,
        multiplier_register_index,
        multiplicand_register_index,
    })
}

#[cfg(test)]
mod tests {
    use super::{ArmMultiplyOpcode, decode_arm_multiply_opcode};

    #[test]
    fn decodes_supported_short_multiply_opcodes() {
        assert_eq!(
            decode_arm_multiply_opcode(0xE011_0392),
            Some(ArmMultiplyOpcode::Multiply {
                set_condition_flags: true,
                destination_register_index: 1,
                multiplier_register_index: 3,
                multiplicand_register_index: 2,
            })
        );
        assert_eq!(
            decode_arm_multiply_opcode(0xE024_5392),
            Some(ArmMultiplyOpcode::MultiplyAccumulate {
                set_condition_flags: false,
                destination_register_index: 4,
                accumulator_register_index: 5,
                multiplier_register_index: 3,
                multiplicand_register_index: 2,
            })
        );
    }

    #[test]
    fn ignores_non_matching_and_long_multiply_opcodes() {
        assert_eq!(decode_arm_multiply_opcode(0xE092_1083), None);
        assert_eq!(decode_arm_multiply_opcode(0xE081_2394), None);
        assert_eq!(decode_arm_multiply_opcode(0xEA00_0001), None);
    }
}
