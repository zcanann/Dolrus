use emulation_arm_core::ArmCondition;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ThumbBranchOpcode {
    ConditionalBranch { condition: ArmCondition, offset_bytes: i32 },
    UnconditionalBranch { offset_bytes: i32 },
    BranchWithLinkPrefix { offset_bytes: i32 },
    BranchWithLinkSuffix { offset_bytes: u32 },
}

const THUMB_CONDITIONAL_BRANCH_CLASS_MASK: u16 = 0xF000;
const THUMB_CONDITIONAL_BRANCH_CLASS_BITS: u16 = 0xD000;
const THUMB_CONDITIONAL_BRANCH_CONDITION_MASK: u16 = 0x0F00;
const THUMB_UNCONDITIONAL_BRANCH_CLASS_MASK: u16 = 0xF800;
const THUMB_UNCONDITIONAL_BRANCH_CLASS_BITS: u16 = 0xE000;
const THUMB_BRANCH_WITH_LINK_PREFIX_CLASS_MASK: u16 = 0xF800;
const THUMB_BRANCH_WITH_LINK_PREFIX_CLASS_BITS: u16 = 0xF000;
const THUMB_BRANCH_WITH_LINK_SUFFIX_CLASS_MASK: u16 = 0xF800;
const THUMB_BRANCH_WITH_LINK_SUFFIX_CLASS_BITS: u16 = 0xF800;
const THUMB_BRANCH_IMMEDIATE_MASK: u16 = 0x07FF;

pub(crate) fn decode_thumb_branch_opcode(opcode: u16) -> Option<ThumbBranchOpcode> {
    if opcode & THUMB_CONDITIONAL_BRANCH_CLASS_MASK == THUMB_CONDITIONAL_BRANCH_CLASS_BITS {
        let condition = decode_thumb_conditional_branch_condition(opcode)?;
        return Some(ThumbBranchOpcode::ConditionalBranch {
            condition,
            offset_bytes: decode_thumb_conditional_branch_offset(opcode),
        });
    }

    if opcode & THUMB_UNCONDITIONAL_BRANCH_CLASS_MASK == THUMB_UNCONDITIONAL_BRANCH_CLASS_BITS {
        return Some(ThumbBranchOpcode::UnconditionalBranch {
            offset_bytes: decode_thumb_unconditional_branch_offset(opcode),
        });
    }

    if opcode & THUMB_BRANCH_WITH_LINK_PREFIX_CLASS_MASK == THUMB_BRANCH_WITH_LINK_PREFIX_CLASS_BITS {
        return Some(ThumbBranchOpcode::BranchWithLinkPrefix {
            offset_bytes: decode_thumb_branch_with_link_prefix_offset(opcode),
        });
    }

    if opcode & THUMB_BRANCH_WITH_LINK_SUFFIX_CLASS_MASK == THUMB_BRANCH_WITH_LINK_SUFFIX_CLASS_BITS {
        return Some(ThumbBranchOpcode::BranchWithLinkSuffix {
            offset_bytes: decode_thumb_branch_with_link_suffix_offset(opcode),
        });
    }

    None
}

fn decode_thumb_conditional_branch_condition(opcode: u16) -> Option<ArmCondition> {
    let raw_condition_bits = ((opcode & THUMB_CONDITIONAL_BRANCH_CONDITION_MASK) >> 8) as u8;
    if raw_condition_bits >= ArmCondition::Always.bits() {
        return None;
    }

    ArmCondition::from_bits(raw_condition_bits).ok()
}

fn decode_thumb_conditional_branch_offset(opcode: u16) -> i32 {
    i32::from((opcode & 0x00FF) as i8) << 1
}

fn decode_thumb_unconditional_branch_offset(opcode: u16) -> i32 {
    (((opcode & THUMB_BRANCH_IMMEDIATE_MASK) as i32) << 21) >> 20
}

fn decode_thumb_branch_with_link_prefix_offset(opcode: u16) -> i32 {
    (((opcode & THUMB_BRANCH_IMMEDIATE_MASK) as i32) << 21) >> 9
}

fn decode_thumb_branch_with_link_suffix_offset(opcode: u16) -> u32 {
    u32::from(opcode & THUMB_BRANCH_IMMEDIATE_MASK) << 1
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmCondition;

    use super::{ThumbBranchOpcode, decode_thumb_branch_opcode};

    #[test]
    fn decodes_conditional_and_unconditional_thumb_branch_opcodes() {
        assert_eq!(
            decode_thumb_branch_opcode(0xD001),
            Some(ThumbBranchOpcode::ConditionalBranch {
                condition: ArmCondition::Equal,
                offset_bytes: 2,
            })
        );
        assert_eq!(
            decode_thumb_branch_opcode(0xD1FE),
            Some(ThumbBranchOpcode::ConditionalBranch {
                condition: ArmCondition::NotEqual,
                offset_bytes: -4,
            })
        );
        assert_eq!(
            decode_thumb_branch_opcode(0xE002),
            Some(ThumbBranchOpcode::UnconditionalBranch { offset_bytes: 4 })
        );
        assert_eq!(
            decode_thumb_branch_opcode(0xE7FE),
            Some(ThumbBranchOpcode::UnconditionalBranch { offset_bytes: -4 })
        );
    }

    #[test]
    fn decodes_thumb_branch_with_link_prefix_and_suffix_halves() {
        assert_eq!(
            decode_thumb_branch_opcode(0xF001),
            Some(ThumbBranchOpcode::BranchWithLinkPrefix { offset_bytes: 4096 })
        );
        assert_eq!(
            decode_thumb_branch_opcode(0xF7FF),
            Some(ThumbBranchOpcode::BranchWithLinkPrefix { offset_bytes: -4096 })
        );
        assert_eq!(
            decode_thumb_branch_opcode(0xF803),
            Some(ThumbBranchOpcode::BranchWithLinkSuffix { offset_bytes: 6 })
        );
    }

    #[test]
    fn ignores_non_branch_thumb_opcodes_and_unsupported_condition_classes() {
        assert_eq!(decode_thumb_branch_opcode(0x4800), None);
        assert_eq!(decode_thumb_branch_opcode(0xDE00), None);
        assert_eq!(decode_thumb_branch_opcode(0xDF00), None);
    }
}
