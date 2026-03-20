use super::super::super::super::GbaMachine;
use super::shared_thumb_condition_failed_assertion_support::{
    THUMB_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE, ThumbConditionFailedSourcePreparation, assert_thumb_condition_failed_branch_prefetch_behavior_for_profile,
};

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_condition_failed_branch_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_thumb_condition_failed_branch_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        THUMB_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
        ThumbConditionFailedSourcePreparation::SeedAfterSourceStep,
    );
}
