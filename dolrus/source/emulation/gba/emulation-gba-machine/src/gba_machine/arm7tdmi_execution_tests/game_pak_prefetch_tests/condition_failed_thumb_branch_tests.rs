use super::super::execution_test_support::{
    build_thumb_game_pak_condition_failed_branch_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_condition_failed_branch_prefetch_test_machine,
};
use super::super::game_pak_prefetch_test_support::{
    assert_thumb_condition_failed_branch_prefetch_behavior, assert_thumb_rom0_to_rom1_condition_failed_branch_prefetch_behavior,
    assert_thumb_rom1_to_rom2_condition_failed_branch_prefetch_behavior,
};

#[test]
fn thumb_game_pak_prefetch_survives_a_condition_failed_branch_and_accelerates_the_fallthrough_fetches() {
    assert_thumb_condition_failed_branch_prefetch_behavior(build_thumb_game_pak_condition_failed_branch_prefetch_test_machine, 0x0000_D10D);
}

#[test]
fn thumb_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_branch() {
    assert_thumb_rom0_to_rom1_condition_failed_branch_prefetch_behavior(
        build_thumb_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine,
        0x0000_D10D,
    );
}

#[test]
fn thumb_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_branch() {
    assert_thumb_rom1_to_rom2_condition_failed_branch_prefetch_behavior(
        build_thumb_game_pak_rom1_to_rom2_condition_failed_branch_prefetch_test_machine,
        0x0000_D10D,
    );
}
