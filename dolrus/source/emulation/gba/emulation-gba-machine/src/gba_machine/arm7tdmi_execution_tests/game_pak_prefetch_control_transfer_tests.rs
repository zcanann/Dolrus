use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::execution_test_support::{
    build_arm_game_pak_control_transfer_prefetch_test_machine, build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine, build_arm_game_pak_program_counter_load_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_program_counter_load_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine, build_thumb_game_pak_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_pop_program_counter_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_pop_program_counter_prefetch_test_machine,
    execute_instruction_cycle_counts, execute_machine_instructions,
};
use super::game_pak_prefetch_test_support::{
    ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO, ARM_BRANCH_PREFETCH_SCENARIO, ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
    ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO, ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
    ARM_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO, ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
    ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO, RegisterExpectation, THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
    THUMB_BRANCH_PREFETCH_SCENARIO, THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
    THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO, THUMB_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO,
    THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO, THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
    arm_load_multiple_program_counter_control_transfer_prefetch_expectation, arm_rom0_to_rom1_branch_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_register_move_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation, arm_single_control_transfer_prefetch_expectation,
    arm_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation,
    arm_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation, assert_arm_mode_three_program_counter_load_prefetch_behavior,
    assert_arm_mode_three_program_counter_load_writeback_prefetch_behavior, assert_arm_rom0_to_rom1_mode_three_program_counter_load_prefetch_behavior,
    assert_arm_rom0_to_rom1_mode_three_program_counter_load_writeback_prefetch_behavior,
    assert_arm_rom0_to_rom1_single_data_transfer_program_counter_load_prefetch_behavior,
    assert_arm_rom0_to_rom1_single_data_transfer_program_counter_load_writeback_prefetch_behavior,
    assert_arm_single_data_transfer_program_counter_load_prefetch_behavior, assert_arm_single_data_transfer_program_counter_load_writeback_prefetch_behavior,
    assert_block_transfer_program_counter_control_transfer_prefetch_behavior, assert_rom0_to_rom1_single_control_transfer_prefetch_behavior,
    assert_rom0_to_rom1_status_restoring_program_counter_control_transfer_prefetch_behavior,
    assert_rom0_to_rom1_thumb_branch_with_link_control_transfer_prefetch_behavior, assert_single_control_transfer_prefetch_behavior,
    assert_status_restoring_program_counter_control_transfer_prefetch_behavior, assert_thumb_branch_with_link_control_transfer_prefetch_behavior,
    thumb_branch_with_link_control_transfer_prefetch_expectation, thumb_pop_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_branch_control_transfer_prefetch_expectation, thumb_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_high_register_move_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_pop_program_counter_control_transfer_prefetch_expectation, thumb_single_control_transfer_prefetch_expectation,
};

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_single_data_transfer_program_counter_control_transfer() {
    assert_arm_single_data_transfer_program_counter_load_prefetch_behavior(
        build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE590_F000, 0x0800_0020, false, 0x0404),
        build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE590_F000, 0x0800_0020, false, 0x4404),
        0xE590_F000,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_single_data_transfer_program_counter_control_transfer_with_writeback() {
    assert_arm_single_data_transfer_program_counter_load_writeback_prefetch_behavior(
        build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE5B0_F004, 0x0800_0020, true, 0x0404),
        build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE5B0_F004, 0x0800_0020, true, 0x4404),
        0xE5B0_F004,
        RegisterExpectation {
            register_index: 0,
            value: 0x0300_0104,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_single_data_transfer_program_counter_control_transfer() {
    assert_arm_rom0_to_rom1_single_data_transfer_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_program_counter_load_prefetch_test_machine(0xE590_F000, false, 0x0414),
        build_arm_game_pak_rom0_to_rom1_program_counter_load_prefetch_test_machine(0xE590_F000, false, 0x4414),
        0xE590_F000,
        28,
        26,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_single_data_transfer_program_counter_control_transfer_with_writeback() {
    assert_arm_rom0_to_rom1_single_data_transfer_program_counter_load_writeback_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_program_counter_load_prefetch_test_machine(0xE5B0_F004, true, 0x0414),
        build_arm_game_pak_rom0_to_rom1_program_counter_load_prefetch_test_machine(0xE5B0_F004, true, 0x4414),
        0xE5B0_F004,
        28,
        26,
        RegisterExpectation {
            register_index: 0,
            value: 0x0300_0104,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_halfword_program_counter_control_transfer_to_bios() {
    assert_arm_rom0_to_rom1_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0B0, false, 0x0414),
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0B0, false, 0x4414),
        0xE1D0_F0B0,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_halfword_program_counter_control_transfer_to_bios_with_writeback() {
    assert_arm_rom0_to_rom1_mode_three_program_counter_load_writeback_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0B4, true, 0x0414),
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0B4, true, 0x4414),
        0xE1F0_F0B4,
        RegisterExpectation {
            register_index: 0,
            value: 0x0300_0104,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_signed_byte_program_counter_control_transfer_to_bios() {
    assert_arm_rom0_to_rom1_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0D0, false, 0x0414),
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0D0, false, 0x4414),
        0xE1D0_F0D0,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_signed_byte_program_counter_control_transfer_to_bios_with_writeback() {
    assert_arm_rom0_to_rom1_mode_three_program_counter_load_writeback_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0D4, true, 0x0414),
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0D4, true, 0x4414),
        0xE1F0_F0D4,
        RegisterExpectation {
            register_index: 0,
            value: 0x0300_0104,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_signed_halfword_program_counter_control_transfer_to_bios() {
    assert_arm_rom0_to_rom1_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0F0, false, 0x0414),
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0F0, false, 0x4414),
        0xE1D0_F0F0,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_signed_halfword_program_counter_control_transfer_to_bios_with_writeback() {
    assert_arm_rom0_to_rom1_mode_three_program_counter_load_writeback_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0F4, true, 0x0414),
        build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0F4, true, 0x4414),
        0xE1F0_F0F4,
        RegisterExpectation {
            register_index: 0,
            value: 0x0300_0104,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_halfword_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0B0, 0x0000_0020, false, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0B0, 0x0000_0020, false, 0x4404),
        0xE1D0_F0B0,
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_halfword_program_counter_load_fetch_with_writeback_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_writeback_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0B4, 0x0000_0020, true, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0B4, 0x0000_0020, true, 0x4404),
        0xE1F0_F0B4,
        RegisterExpectation {
            register_index: 0,
            value: 0x0300_0104,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_byte_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0D0, 0x0000_0020, false, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0D0, 0x0000_0020, false, 0x4404),
        0xE1D0_F0D0,
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_byte_program_counter_load_fetch_with_writeback_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_writeback_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0D4, 0x0000_0020, true, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0D4, 0x0000_0020, true, 0x4404),
        0xE1F0_F0D4,
        RegisterExpectation {
            register_index: 0,
            value: 0x0300_0104,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_halfword_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0F0, 0x0000_0020, false, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0F0, 0x0000_0020, false, 0x4404),
        0xE1D0_F0F0,
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_halfword_program_counter_load_fetch_with_writeback_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_writeback_prefetch_behavior(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0F4, 0x0000_0020, true, 0x0404),
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0F4, 0x0000_0020, true, 0x4404),
        0xE1F0_F0F4,
        RegisterExpectation {
            register_index: 0,
            value: 0x0300_0104,
        },
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_load_multiple_program_counter_control_transfer() {
    assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
        build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(0x0404),
        build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(0x4404),
        arm_load_multiple_program_counter_control_transfer_prefetch_expectation(23, 22),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_empty_load_multiple_control_transfer() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<2>(build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<2>(build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(0x4414));
    let machine = execute_machine_instructions(build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(0x4414), 2);

    assert_eq!(baseline_cycle_counts, [43, 10]);
    assert_eq!(prefetched_cycle_counts, [45, 10]);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0300_0140);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0A00_002C
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_load_multiple_program_counter_control_transfer() {
    assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_load_multiple_program_counter_prefetch_test_machine(0x0414),
        build_arm_game_pak_rom0_to_rom1_load_multiple_program_counter_prefetch_test_machine(0x4414),
        arm_rom0_to_rom1_load_multiple_program_counter_control_transfer_prefetch_expectation(29, 27),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_special_load_multiple_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
        build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine(0x0404),
        build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine(0x4404),
        arm_special_load_multiple_program_counter_control_transfer_prefetch_expectation(17, 16),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_special_load_multiple_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_special_load_multiple_program_counter_prefetch_test_machine(0x0414),
        build_arm_game_pak_rom0_to_rom1_special_load_multiple_program_counter_prefetch_test_machine(0x4414),
        arm_rom0_to_rom1_special_load_multiple_program_counter_control_transfer_prefetch_expectation(19, 17),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_status_restoring_register_move_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_status_restoring_program_counter_control_transfer_prefetch_behavior(
        build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine(0x0404),
        build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine(0x4404),
        arm_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation(13, 8),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_status_restoring_register_move_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_rom0_to_rom1_status_restoring_program_counter_control_transfer_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_status_restoring_register_move_program_counter_prefetch_test_machine(0x0414),
        build_arm_game_pak_rom0_to_rom1_status_restoring_register_move_program_counter_prefetch_test_machine(0x4414),
        arm_rom0_to_rom1_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation(16, 16),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_status_restoring_immediate_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_rom0_to_rom1_status_restoring_program_counter_control_transfer_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_status_restoring_immediate_program_counter_prefetch_test_machine(0x0414),
        build_arm_game_pak_rom0_to_rom1_status_restoring_immediate_program_counter_prefetch_test_machine(0x4414),
        arm_rom0_to_rom1_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation(8, 8),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_status_restoring_immediate_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_status_restoring_program_counter_control_transfer_prefetch_behavior(
        build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine(0x0404),
        build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine(0x4404),
        arm_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation(8, 3),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_branch_immediate_control_transfer() {
    assert_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x0404, ARM_BRANCH_PREFETCH_SCENARIO),
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x4404, ARM_BRANCH_PREFETCH_SCENARIO),
        arm_single_control_transfer_prefetch_expectation(
            ARM_BRANCH_PREFETCH_SCENARIO,
            19,
            14,
            None,
            None,
            RegisterExpectation { register_index: 4, value: 4 },
        ),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_branch_immediate_control_transfer() {
    assert_rom0_to_rom1_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x0414, ARM_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO),
        build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x4414, ARM_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO),
        arm_rom0_to_rom1_branch_control_transfer_prefetch_expectation(26, 26),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_branch_with_link_control_transfer() {
    assert_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x0404, ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x4404, ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        arm_single_control_transfer_prefetch_expectation(
            ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
            19,
            14,
            None,
            Some(RegisterExpectation {
                register_index: ARM_LINK_REGISTER_INDEX,
                value: 0x0800_0008,
            }),
            RegisterExpectation { register_index: 5, value: 5 },
        ),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_branch_with_link_control_transfer() {
    assert_rom0_to_rom1_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x0414, ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x4414, ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        arm_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation(26, 26),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_register_move_program_counter_control_transfer() {
    assert_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x0404, ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x4404, ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        arm_single_control_transfer_prefetch_expectation(
            ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
            19,
            14,
            None,
            None,
            RegisterExpectation { register_index: 6, value: 6 },
        ),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_register_move_program_counter_control_transfer() {
    assert_rom0_to_rom1_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x0414, ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x4414, ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        arm_rom0_to_rom1_register_move_program_counter_control_transfer_prefetch_expectation(26, 26),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_branch_exchange_control_transfer_when_switching_to_thumb_mode() {
    assert_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x0404, ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO),
        build_arm_game_pak_control_transfer_prefetch_test_machine(0x4404, ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO),
        arm_single_control_transfer_prefetch_expectation(
            ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
            13,
            8,
            Some(ArmExecutionMode::Thumb),
            None,
            RegisterExpectation { register_index: 5, value: 5 },
        ),
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_branch_exchange_control_transfer_when_switching_to_thumb_mode() {
    assert_rom0_to_rom1_single_control_transfer_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x0414, ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO),
        build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x4414, ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO),
        arm_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation(16, 16),
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_unconditional_branch_control_transfer() {
    assert_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x0404, THUMB_BRANCH_PREFETCH_SCENARIO),
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x4404, THUMB_BRANCH_PREFETCH_SCENARIO),
        thumb_single_control_transfer_prefetch_expectation(
            THUMB_BRANCH_PREFETCH_SCENARIO,
            10,
            8,
            None,
            None,
            RegisterExpectation { register_index: 5, value: 5 },
        ),
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_unconditional_branch_control_transfer() {
    assert_rom0_to_rom1_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x0414, THUMB_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO),
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x4414, THUMB_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO),
        thumb_rom0_to_rom1_branch_control_transfer_prefetch_expectation(14, 14),
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_branch_with_link_control_transfer() {
    assert_thumb_branch_with_link_control_transfer_prefetch_behavior(
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x0404, THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x4404, THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        thumb_branch_with_link_control_transfer_prefetch_expectation(3, 1, 10, 8),
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_branch_with_link_control_transfer() {
    assert_rom0_to_rom1_thumb_branch_with_link_control_transfer_prefetch_behavior(
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x0414, THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x4414, THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO),
        thumb_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation(4, 4, 12, 12),
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_high_register_move_program_counter_control_transfer() {
    assert_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x0404, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x4404, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        thumb_single_control_transfer_prefetch_expectation(
            THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
            10,
            8,
            None,
            None,
            RegisterExpectation { register_index: 6, value: 6 },
        ),
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_high_register_move_program_counter_control_transfer() {
    assert_rom0_to_rom1_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(
            0x0414,
            THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        ),
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(
            0x4414,
            THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        ),
        thumb_rom0_to_rom1_high_register_move_program_counter_control_transfer_prefetch_expectation(14, 14),
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_pop_program_counter_control_transfer() {
    assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
        build_thumb_game_pak_pop_program_counter_prefetch_test_machine(0x0404),
        build_thumb_game_pak_pop_program_counter_prefetch_test_machine(0x4404),
        thumb_pop_program_counter_control_transfer_prefetch_expectation(14, 13),
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_pop_program_counter_control_transfer() {
    assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
        build_thumb_game_pak_rom0_to_rom1_pop_program_counter_prefetch_test_machine(0x0414),
        build_thumb_game_pak_rom0_to_rom1_pop_program_counter_prefetch_test_machine(0x4414),
        thumb_rom0_to_rom1_pop_program_counter_control_transfer_prefetch_expectation(17, 21),
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_empty_load_multiple_control_transfer() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<2>(build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<2>(build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(0x4414));
    let machine = execute_machine_instructions(build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(0x4414), 2);

    assert_eq!(baseline_cycle_counts, [31, 5]);
    assert_eq!(prefetched_cycle_counts, [31, 5]);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0300_0140);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0A00_0026
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_branch_exchange_control_transfer_when_switching_to_arm_mode() {
    assert_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x0404, THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO),
        build_thumb_game_pak_control_transfer_prefetch_test_machine(0x4404, THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO),
        thumb_single_control_transfer_prefetch_expectation(
            THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
            16,
            14,
            Some(ArmExecutionMode::Arm),
            None,
            RegisterExpectation { register_index: 4, value: 4 },
        ),
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_branch_exchange_control_transfer_when_switching_to_arm_mode() {
    assert_rom0_to_rom1_single_control_transfer_prefetch_behavior(
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x0414, THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO),
        build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(0x4414, THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO),
        thumb_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation(24, 24),
    );
}
