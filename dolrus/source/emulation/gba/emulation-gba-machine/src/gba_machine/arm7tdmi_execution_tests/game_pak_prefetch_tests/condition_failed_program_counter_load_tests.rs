use super::super::execution_test_support::{
    build_arm_game_pak_condition_failed_empty_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_empty_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_empty_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_empty_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_empty_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_empty_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
};
use super::super::game_pak_prefetch_test_support::{
    RegisterExpectation, assert_arm_condition_failed_program_counter_load_prefetch_behavior,
    assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior,
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_load_prefetch_behavior,
    assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior,
    assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_load_prefetch_behavior,
};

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
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_empty_load_multiple_program_counter_write_without_updating_the_base_register()
 {
    assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_empty_load_multiple_program_counter_prefetch_test_machine,
        0x18B2_0000,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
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
fn arm_game_pak_prefetch_carries_rom0_to_rom1_fallthrough_credit_across_a_condition_failed_empty_status_restoring_load_multiple_program_counter_write_without_restoring_spsr_or_updating_the_base_register()
 {
    assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_condition_failed_empty_special_load_multiple_program_counter_prefetch_test_machine,
        0x18D2_0000,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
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
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_empty_load_multiple_program_counter_write_without_updating_the_base_register()
 {
    assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_empty_load_multiple_program_counter_prefetch_test_machine,
        0x18B2_0000,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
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
fn arm_game_pak_prefetch_carries_rom1_to_rom2_fallthrough_credit_across_a_condition_failed_empty_status_restoring_load_multiple_program_counter_write_without_restoring_spsr_or_updating_the_base_register()
 {
    assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom1_to_rom2_condition_failed_empty_special_load_multiple_program_counter_prefetch_test_machine,
        0x18D2_0000,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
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
fn arm_game_pak_prefetch_survives_a_condition_failed_empty_load_multiple_program_counter_write_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_empty_load_multiple_program_counter_prefetch_test_machine,
        0x18B2_0000,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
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
fn arm_game_pak_prefetch_survives_a_condition_failed_empty_status_restoring_load_multiple_program_counter_write_without_restoring_spsr_or_updating_the_base_register()
 {
    assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_empty_special_load_multiple_program_counter_prefetch_test_machine,
        0x18D2_0000,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}
