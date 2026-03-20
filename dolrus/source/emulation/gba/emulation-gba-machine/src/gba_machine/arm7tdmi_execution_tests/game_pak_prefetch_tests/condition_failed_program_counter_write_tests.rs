use super::super::execution_test_support::{
    build_arm_game_pak_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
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
