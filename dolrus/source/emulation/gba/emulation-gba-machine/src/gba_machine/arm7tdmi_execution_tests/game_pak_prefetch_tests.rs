use emulation_arm_core::ARM_LINK_REGISTER_INDEX;

use super::execution_test_support::{
    build_arm_game_pak_condition_failed_branch_exchange_prefetch_test_machine, build_arm_game_pak_condition_failed_branch_prefetch_test_machine,
    build_arm_game_pak_condition_failed_branch_with_link_prefetch_test_machine,
    build_arm_game_pak_condition_failed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_iwram_load_multiple_prefetch_test_machine, build_arm_game_pak_literal_load_test_machine,
    build_arm_game_pak_multiply_prefetch_test_machine, build_arm_game_pak_prefetch_test_machine, build_arm_game_pak_register_shift_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_branch_with_link_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_literal_load_test_machine,
    build_arm_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_multiply_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_register_shift_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_branch_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_branch_with_link_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_empty_store_multiple_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_literal_load_test_machine,
    build_arm_game_pak_rom1_to_rom2_load_multiple_prefetch_test_machine, build_arm_game_pak_rom1_to_rom2_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_store_multiple_prefetch_test_machine, build_thumb_game_pak_condition_failed_branch_prefetch_test_machine,
    build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine, build_thumb_game_pak_literal_load_test_machine, build_thumb_game_pak_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_condition_failed_branch_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_literal_load_test_machine,
    build_thumb_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine, build_thumb_game_pak_rom1_to_rom2_condition_failed_branch_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_empty_store_multiple_prefetch_test_machine, build_thumb_game_pak_rom1_to_rom2_literal_load_test_machine,
    build_thumb_game_pak_rom1_to_rom2_load_multiple_prefetch_test_machine, build_thumb_game_pak_rom1_to_rom2_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_store_multiple_prefetch_test_machine,
};
use super::game_pak_prefetch_test_support::{
    RegisterExpectation, assert_arm_condition_failed_program_counter_load_prefetch_behavior,
    assert_arm_condition_failed_program_counter_write_prefetch_behavior,
    assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior,
    assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior, assert_arm_iwram_load_multiple_prefetch_behavior,
    assert_arm_literal_load_prefetch_penalty_behavior, assert_arm_multiply_prefetch_behavior, assert_arm_non_rom_fallthrough_prefetch_behavior,
    assert_arm_register_shift_prefetch_behavior, assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_load_prefetch_behavior,
    assert_arm_rom0_to_rom1_empty_store_multiple_prefetch_behavior, assert_arm_rom0_to_rom1_fallthrough_prefetch_behavior,
    assert_arm_rom0_to_rom1_literal_load_prefetch_barrier_behavior, assert_arm_rom0_to_rom1_load_multiple_prefetch_behavior,
    assert_arm_rom0_to_rom1_multiply_prefetch_behavior, assert_arm_rom0_to_rom1_register_shift_prefetch_behavior,
    assert_arm_rom0_to_rom1_store_multiple_prefetch_behavior, assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior,
    assert_arm_rom1_to_rom2_condition_failed_program_counter_write_prefetch_behavior,
    assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior,
    assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_load_prefetch_behavior,
    assert_arm_rom1_to_rom2_empty_store_multiple_prefetch_behavior, assert_arm_rom1_to_rom2_fallthrough_prefetch_behavior,
    assert_arm_rom1_to_rom2_literal_load_prefetch_barrier_behavior, assert_arm_rom1_to_rom2_load_multiple_prefetch_behavior,
    assert_arm_rom1_to_rom2_store_multiple_prefetch_behavior, assert_thumb_condition_failed_branch_prefetch_behavior,
    assert_thumb_iwram_load_multiple_prefetch_behavior, assert_thumb_literal_load_prefetch_penalty_behavior,
    assert_thumb_non_rom_fallthrough_prefetch_behavior, assert_thumb_rom0_to_rom1_condition_failed_branch_prefetch_behavior,
    assert_thumb_rom0_to_rom1_empty_store_multiple_prefetch_behavior, assert_thumb_rom0_to_rom1_fallthrough_prefetch_behavior,
    assert_thumb_rom0_to_rom1_literal_load_prefetch_barrier_behavior, assert_thumb_rom0_to_rom1_load_multiple_prefetch_behavior,
    assert_thumb_rom0_to_rom1_store_multiple_prefetch_behavior, assert_thumb_rom1_to_rom2_condition_failed_branch_prefetch_behavior,
    assert_thumb_rom1_to_rom2_empty_store_multiple_prefetch_behavior, assert_thumb_rom1_to_rom2_fallthrough_prefetch_behavior,
    assert_thumb_rom1_to_rom2_literal_load_prefetch_barrier_behavior, assert_thumb_rom1_to_rom2_load_multiple_prefetch_behavior,
    assert_thumb_rom1_to_rom2_store_multiple_prefetch_behavior,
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
fn game_pak_prefetch_can_cover_multiple_future_arm_fetches_after_a_non_rom_load() {
    assert_arm_non_rom_fallthrough_prefetch_behavior(build_arm_game_pak_prefetch_test_machine);
}

#[test]
fn game_pak_prefetch_can_cover_multiple_future_thumb_fetches_after_a_non_rom_load() {
    assert_thumb_non_rom_fallthrough_prefetch_behavior(build_thumb_game_pak_prefetch_test_machine);
}

#[test]
fn thumb_game_pak_prefetch_carries_cross_region_fetch_credit_from_rom0_into_rom1() {
    assert_thumb_rom0_to_rom1_fallthrough_prefetch_behavior(build_thumb_game_pak_rom0_to_rom1_prefetch_test_machine);
}

#[test]
fn arm_game_pak_prefetch_carries_cross_region_fetch_credit_from_rom0_into_rom1() {
    assert_arm_rom0_to_rom1_fallthrough_prefetch_behavior(build_arm_game_pak_rom0_to_rom1_prefetch_test_machine);
}

#[test]
fn thumb_game_pak_prefetch_carries_cross_region_fetch_credit_from_rom1_into_rom2() {
    assert_thumb_rom1_to_rom2_fallthrough_prefetch_behavior(build_thumb_game_pak_rom1_to_rom2_prefetch_test_machine);
}

#[test]
fn arm_game_pak_prefetch_carries_cross_region_fetch_credit_from_rom1_into_rom2() {
    assert_arm_rom1_to_rom2_fallthrough_prefetch_behavior(build_arm_game_pak_rom1_to_rom2_prefetch_test_machine);
}

#[test]
fn thumb_game_pak_prefetch_carries_buffered_block_transfer_credit_from_rom0_into_rom1() {
    assert_thumb_rom0_to_rom1_empty_store_multiple_prefetch_behavior(build_thumb_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine);
}

#[test]
fn thumb_game_pak_prefetch_carries_non_empty_block_transfer_credit_from_rom0_into_rom1() {
    assert_thumb_rom0_to_rom1_store_multiple_prefetch_behavior(build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine);
}

#[test]
fn arm_game_pak_prefetch_carries_buffered_block_transfer_credit_from_rom0_into_rom1() {
    assert_arm_rom0_to_rom1_empty_store_multiple_prefetch_behavior(build_arm_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine);
}

#[test]
fn arm_game_pak_prefetch_carries_non_empty_block_transfer_credit_from_rom0_into_rom1() {
    assert_arm_rom0_to_rom1_store_multiple_prefetch_behavior(build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine);
}

#[test]
fn arm_game_pak_prefetch_carries_load_multiple_credit_from_rom0_into_rom1() {
    assert_arm_rom0_to_rom1_load_multiple_prefetch_behavior(build_arm_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine);
}

#[test]
fn thumb_game_pak_prefetch_carries_load_multiple_credit_from_rom0_into_rom1() {
    assert_thumb_rom0_to_rom1_load_multiple_prefetch_behavior(build_thumb_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine);
}

#[test]
fn arm_game_pak_literal_loads_pay_the_rom_fetch_penalty_after_the_data_access() {
    assert_arm_literal_load_prefetch_penalty_behavior(build_arm_game_pak_prefetch_test_machine, build_arm_game_pak_literal_load_test_machine);
}

#[test]
fn thumb_game_pak_literal_loads_pay_the_rom_fetch_penalty_after_the_data_access() {
    assert_thumb_literal_load_prefetch_penalty_behavior(build_thumb_game_pak_prefetch_test_machine, build_thumb_game_pak_literal_load_test_machine);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_a_rom0_to_rom1_literal_load_data_access() {
    assert_arm_rom0_to_rom1_literal_load_prefetch_barrier_behavior(build_arm_game_pak_rom0_to_rom1_literal_load_test_machine);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_a_rom0_to_rom1_literal_load_data_access() {
    assert_thumb_rom0_to_rom1_literal_load_prefetch_barrier_behavior(build_thumb_game_pak_rom0_to_rom1_literal_load_test_machine);
}

#[test]
fn arm_game_pak_prefetch_carries_buffered_block_transfer_credit_from_rom1_into_rom2() {
    assert_arm_rom1_to_rom2_empty_store_multiple_prefetch_behavior(build_arm_game_pak_rom1_to_rom2_empty_store_multiple_prefetch_test_machine);
}

#[test]
fn arm_game_pak_prefetch_carries_non_empty_block_transfer_credit_from_rom1_into_rom2() {
    assert_arm_rom1_to_rom2_store_multiple_prefetch_behavior(build_arm_game_pak_rom1_to_rom2_store_multiple_prefetch_test_machine);
}

#[test]
fn arm_game_pak_prefetch_carries_load_multiple_credit_from_rom1_into_rom2() {
    assert_arm_rom1_to_rom2_load_multiple_prefetch_behavior(build_arm_game_pak_rom1_to_rom2_load_multiple_prefetch_test_machine);
}

#[test]
fn thumb_game_pak_prefetch_carries_buffered_block_transfer_credit_from_rom1_into_rom2() {
    assert_thumb_rom1_to_rom2_empty_store_multiple_prefetch_behavior(build_thumb_game_pak_rom1_to_rom2_empty_store_multiple_prefetch_test_machine);
}

#[test]
fn thumb_game_pak_prefetch_carries_non_empty_block_transfer_credit_from_rom1_into_rom2() {
    assert_thumb_rom1_to_rom2_store_multiple_prefetch_behavior(build_thumb_game_pak_rom1_to_rom2_store_multiple_prefetch_test_machine);
}

#[test]
fn thumb_game_pak_prefetch_carries_load_multiple_credit_from_rom1_into_rom2() {
    assert_thumb_rom1_to_rom2_load_multiple_prefetch_behavior(build_thumb_game_pak_rom1_to_rom2_load_multiple_prefetch_test_machine);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_a_rom1_to_rom2_literal_load_data_access() {
    assert_arm_rom1_to_rom2_literal_load_prefetch_barrier_behavior(build_arm_game_pak_rom1_to_rom2_literal_load_test_machine);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_a_rom1_to_rom2_literal_load_data_access() {
    assert_thumb_rom1_to_rom2_literal_load_prefetch_barrier_behavior(build_thumb_game_pak_rom1_to_rom2_literal_load_test_machine);
}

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
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_single_data_transfer_program_counter_load() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_prefetch_test_machine,
        0x1592_F000,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_single_data_transfer_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_writeback_prefetch_test_machine,
        0x15B2_F004,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_halfword_program_counter_load() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0B0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_halfword_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0B4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_signed_byte_program_counter_load() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
        0x11D2_F0D0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_signed_byte_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0D4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_signed_halfword_program_counter_load() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0F0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_signed_halfword_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0F4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_load_multiple_program_counter_write_without_loading_registers() {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_load_multiple_program_counter_prefetch_test_machine,
        0x18B2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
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
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_status_restoring_load_multiple_program_counter_write_without_restoring_spsr()
 {
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
        0x18D2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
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
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_single_data_transfer_program_counter_load() {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_load_program_counter_prefetch_test_machine,
        0x1592_F000,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_single_data_transfer_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_load_program_counter_writeback_prefetch_test_machine,
        0x15B2_F004,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_halfword_program_counter_load() {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0B0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_halfword_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0B4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_signed_byte_program_counter_load() {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
        0x11D2_F0D0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_signed_byte_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0D4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_signed_halfword_program_counter_load() {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0F0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_signed_halfword_program_counter_load_with_writeback_without_updating_the_base_register()
 {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0F4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_load_multiple_program_counter_write_without_loading_registers() {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_load_multiple_program_counter_prefetch_test_machine,
        0x18B2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
    );
}

#[test]
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_status_restoring_load_multiple_program_counter_write_without_restoring_spsr()
 {
    assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
        0x18D2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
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

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_single_data_transfer_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_load_program_counter_prefetch_test_machine,
        0x1592_F000,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_single_data_transfer_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_load_program_counter_writeback_prefetch_test_machine,
        0x15B2_F004,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_halfword_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0B0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_halfword_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0B4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_byte_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
        0x11D2_F0D0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_byte_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0D4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_halfword_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0F0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_halfword_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0F4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_load_multiple_program_counter_write_without_loading_registers() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_load_multiple_program_counter_prefetch_test_machine,
        0x18B2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_status_restoring_load_multiple_program_counter_write_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
        0x18D2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
    );
}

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

#[test]
fn arm_game_pak_prefetch_banks_future_fetches_from_the_corrected_iwram_load_multiple_body() {
    assert_arm_iwram_load_multiple_prefetch_behavior(build_arm_game_pak_iwram_load_multiple_prefetch_test_machine);
}

#[test]
fn thumb_game_pak_prefetch_banks_future_fetches_from_the_corrected_iwram_load_multiple_body() {
    assert_thumb_iwram_load_multiple_prefetch_behavior(build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine);
}

#[test]
fn game_pak_prefetch_reduces_both_the_current_and_following_arm_fetches_after_a_short_register_shift_wait() {
    assert_arm_register_shift_prefetch_behavior(build_arm_game_pak_register_shift_prefetch_test_machine);
}

#[test]
fn game_pak_prefetch_banks_a_short_register_shift_wait_into_the_first_rom1_fetch_at_the_rom0_boundary() {
    assert_arm_rom0_to_rom1_register_shift_prefetch_behavior(build_arm_game_pak_rom0_to_rom1_register_shift_prefetch_test_machine);
}

#[test]
fn game_pak_prefetch_can_partially_hide_the_second_future_arm_fetch_after_a_rom_multiply_wait() {
    assert_arm_multiply_prefetch_behavior(build_arm_game_pak_multiply_prefetch_test_machine);
}

#[test]
fn game_pak_prefetch_banks_a_rom_boundary_multiply_wait_into_the_first_rom1_fetch() {
    assert_arm_rom0_to_rom1_multiply_prefetch_behavior(build_arm_game_pak_rom0_to_rom1_multiply_prefetch_test_machine);
}
