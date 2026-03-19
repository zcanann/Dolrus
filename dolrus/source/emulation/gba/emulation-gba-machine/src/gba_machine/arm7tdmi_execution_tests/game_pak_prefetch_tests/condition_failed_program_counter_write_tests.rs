use emulation_arm_core::ARM_LINK_REGISTER_INDEX;

use super::super::execution_test_support::{
    build_arm_game_pak_condition_failed_branch_exchange_prefetch_test_machine, build_arm_game_pak_condition_failed_branch_prefetch_test_machine,
    build_arm_game_pak_condition_failed_branch_with_link_prefetch_test_machine,
    build_arm_game_pak_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_with_link_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_branch_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_branch_with_link_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
};
use super::super::game_pak_prefetch_test_support::{
    RegisterExpectation, assert_arm_condition_failed_program_counter_write_prefetch_behavior,
    assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior,
    assert_arm_rom1_to_rom2_condition_failed_program_counter_write_prefetch_behavior,
    assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior,
};

const EMPTY_REGISTER_EXPECTATIONS: &[RegisterExpectation] = &[];
const BRANCH_WITH_LINK_REGISTER_EXPECTATIONS: &[RegisterExpectation] = &[RegisterExpectation {
    register_index: ARM_LINK_REGISTER_INDEX,
    value: 0x1234_5678,
}];
const BRANCH_EXCHANGE_REGISTER_EXPECTATIONS: &[RegisterExpectation] = &[RegisterExpectation {
    register_index: 3,
    value: 0x0A00_0021,
}];
const ROM1_TO_ROM2_BRANCH_EXCHANGE_REGISTER_EXPECTATIONS: &[RegisterExpectation] = &[RegisterExpectation {
    register_index: 3,
    value: 0x0C00_0021,
}];

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_branch_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_condition_failed_branch_prefetch_test_machine,
        0x1A00_0005,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_branch_with_link_without_updating_the_link_register() {
    assert_arm_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_condition_failed_branch_with_link_prefetch_test_machine,
        0x1B00_0005,
        BRANCH_WITH_LINK_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_branch_exchange_without_switching_execution_mode() {
    assert_arm_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_condition_failed_branch_exchange_prefetch_test_machine,
        0x112F_FF13,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_branch() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine,
        0x1A00_0005,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_branch_with_link_without_updating_the_link_register() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_branch_with_link_prefetch_test_machine,
        0x1B00_0005,
        BRANCH_WITH_LINK_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_branch_exchange_without_switching_execution_mode() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_branch_exchange_prefetch_test_machine,
        0x112F_FF13,
        BRANCH_EXCHANGE_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_register_move_program_counter_write() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_register_move_program_counter_prefetch_test_machine,
        0x11A0_F002,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_immediate_program_counter_write() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_immediate_program_counter_prefetch_test_machine,
        0x128F_F014,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_status_restoring_register_move_program_counter_write_without_restoring_spsr()
 {
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
        0x11B0_F002,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_status_restoring_immediate_program_counter_write_without_restoring_spsr()
 {
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
        0x13B0_F021,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_branch() {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_branch_prefetch_test_machine,
        0x1A00_0005,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_branch_with_link_without_updating_the_link_register() {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_branch_with_link_prefetch_test_machine,
        0x1B00_0005,
        BRANCH_WITH_LINK_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_branch_exchange_without_switching_execution_mode() {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_branch_exchange_prefetch_test_machine,
        0x112F_FF13,
        ROM1_TO_ROM2_BRANCH_EXCHANGE_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_register_move_program_counter_write() {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_register_move_program_counter_prefetch_test_machine,
        0x11A0_F002,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_immediate_program_counter_write() {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_immediate_program_counter_prefetch_test_machine,
        0x128F_F014,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_status_restoring_register_move_program_counter_write_without_restoring_spsr()
 {
    assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
        0x11B0_F002,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_status_restoring_immediate_program_counter_write_without_restoring_spsr()
 {
    assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
        0x13B0_F021,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_register_move_program_counter_write_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_condition_failed_register_move_program_counter_prefetch_test_machine,
        0x11A0_F002,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_immediate_program_counter_write_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_write_prefetch_behavior(
        build_arm_game_pak_condition_failed_immediate_program_counter_prefetch_test_machine,
        0x128F_F014,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_status_restoring_register_move_program_counter_write_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
        0x11B0_F002,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_status_restoring_immediate_program_counter_write_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
        0x13B0_F021,
    );
}
