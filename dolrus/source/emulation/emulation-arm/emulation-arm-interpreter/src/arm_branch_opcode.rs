const ARM_BRANCH_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_BRANCH_CLASS_BITS: u32 = 0x0A00_0000;
const ARM_BRANCH_LINK_BIT: u32 = 1 << 24;
const ARM_BRANCH_IMMEDIATE_MASK: u32 = 0x00FF_FFFF;
const ARM_BRANCH_EXCHANGE_MASK: u32 = 0x0FFF_FFF0;
const ARM_BRANCH_EXCHANGE_BITS: u32 = 0x012F_FF10;
const ARM_BRANCH_EXCHANGE_REGISTER_MASK: u32 = 0x0000_000F;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArmBranchOpcode {
    Branch { offset_bytes: i32 },
    BranchWithLink { offset_bytes: i32 },
    BranchExchange { register_index: usize },
}

pub(crate) fn decode_arm_branch_opcode(opcode: u32) -> Option<ArmBranchOpcode> {
    if opcode & ARM_BRANCH_EXCHANGE_MASK == ARM_BRANCH_EXCHANGE_BITS {
        return Some(ArmBranchOpcode::BranchExchange {
            register_index: (opcode & ARM_BRANCH_EXCHANGE_REGISTER_MASK) as usize,
        });
    }

    if opcode & ARM_BRANCH_CLASS_MASK != ARM_BRANCH_CLASS_BITS {
        return None;
    }

    let offset_bytes = (((opcode & ARM_BRANCH_IMMEDIATE_MASK) << 8) as i32) >> 6;
    if opcode & ARM_BRANCH_LINK_BIT == 0 {
        Some(ArmBranchOpcode::Branch { offset_bytes })
    } else {
        Some(ArmBranchOpcode::BranchWithLink { offset_bytes })
    }
}

#[cfg(test)]
mod tests {
    use super::{ArmBranchOpcode, decode_arm_branch_opcode};

    #[test]
    fn decodes_branch_and_branch_with_link_offsets() {
        assert_eq!(decode_arm_branch_opcode(0xEA00_0001), Some(ArmBranchOpcode::Branch { offset_bytes: 4 }));
        assert_eq!(
            decode_arm_branch_opcode(0xEBFF_FFFE),
            Some(ArmBranchOpcode::BranchWithLink { offset_bytes: -8 })
        );
    }

    #[test]
    fn decodes_branch_exchange_register_indices() {
        assert_eq!(
            decode_arm_branch_opcode(0xE12F_FF13),
            Some(ArmBranchOpcode::BranchExchange { register_index: 3 })
        );
    }

    #[test]
    fn ignores_non_branch_arm_opcodes() {
        assert_eq!(decode_arm_branch_opcode(0xE3A0_0001), None);
    }
}
