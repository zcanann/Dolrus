use super::execution_test_support::{
    build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine, build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_status_restoring_register_move_program_counter_prefetch_test_machine, build_thumb_game_pak_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_pop_program_counter_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine, build_thumb_game_pak_rom0_to_rom1_pop_program_counter_prefetch_test_machine,
};
use super::game_pak_prefetch_test_support::{
    ArmProgramCounterLoadWriteback, GamePakRom0ToRom1SingleControlTransferPrefetchScenario, GamePakSingleControlTransferPrefetchScenario,
    THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO, THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO, arm_halfword_program_counter_load_prefetch_scenario,
    arm_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_halfword_program_counter_load_prefetch_scenario, arm_rom0_to_rom1_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_signed_byte_program_counter_load_prefetch_scenario, arm_rom0_to_rom1_signed_halfword_program_counter_load_prefetch_scenario,
    arm_rom0_to_rom1_single_data_transfer_program_counter_load_prefetch_scenario,
    arm_rom0_to_rom1_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation,
    arm_signed_byte_program_counter_load_prefetch_scenario, arm_signed_halfword_program_counter_load_prefetch_scenario,
    arm_single_data_transfer_program_counter_load_prefetch_scenario, arm_special_load_multiple_program_counter_control_transfer_prefetch_expectation,
    arm_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation,
    arm_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation, assert_arm_program_counter_load_prefetch_scenario,
    assert_block_transfer_program_counter_control_transfer_prefetch_behavior, assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario,
    assert_game_pak_single_control_transfer_prefetch_scenario, assert_rom0_to_rom1_status_restoring_program_counter_control_transfer_prefetch_behavior,
    assert_rom0_to_rom1_thumb_branch_with_link_control_transfer_prefetch_behavior, assert_status_restoring_program_counter_control_transfer_prefetch_behavior,
    assert_thumb_branch_with_link_control_transfer_prefetch_behavior, thumb_branch_with_link_control_transfer_prefetch_expectation,
    thumb_pop_program_counter_control_transfer_prefetch_expectation, thumb_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_pop_program_counter_control_transfer_prefetch_expectation,
};

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_single_data_transfer_program_counter_control_transfer() {
    assert_arm_program_counter_load_prefetch_scenario(arm_single_data_transfer_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Disabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_single_data_transfer_program_counter_control_transfer_with_writeback() {
    assert_arm_program_counter_load_prefetch_scenario(arm_single_data_transfer_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Enabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_single_data_transfer_program_counter_control_transfer() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom0_to_rom1_single_data_transfer_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Disabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_single_data_transfer_program_counter_control_transfer_with_writeback() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom0_to_rom1_single_data_transfer_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Enabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_halfword_program_counter_control_transfer_to_bios() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom0_to_rom1_halfword_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Disabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_halfword_program_counter_control_transfer_to_bios_with_writeback() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom0_to_rom1_halfword_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Enabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_signed_byte_program_counter_control_transfer_to_bios() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom0_to_rom1_signed_byte_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Disabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_signed_byte_program_counter_control_transfer_to_bios_with_writeback() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom0_to_rom1_signed_byte_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Enabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_signed_halfword_program_counter_control_transfer_to_bios() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom0_to_rom1_signed_halfword_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Disabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_signed_halfword_program_counter_control_transfer_to_bios_with_writeback() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom0_to_rom1_signed_halfword_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Enabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_reduces_halfword_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_program_counter_load_prefetch_scenario(arm_halfword_program_counter_load_prefetch_scenario(ArmProgramCounterLoadWriteback::Disabled));
}

#[test]
fn arm_game_pak_prefetch_reduces_halfword_program_counter_load_fetch_with_writeback_before_a_bios_control_transfer_refill() {
    assert_arm_program_counter_load_prefetch_scenario(arm_halfword_program_counter_load_prefetch_scenario(ArmProgramCounterLoadWriteback::Enabled));
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_byte_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_program_counter_load_prefetch_scenario(arm_signed_byte_program_counter_load_prefetch_scenario(ArmProgramCounterLoadWriteback::Disabled));
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_byte_program_counter_load_fetch_with_writeback_before_a_bios_control_transfer_refill() {
    assert_arm_program_counter_load_prefetch_scenario(arm_signed_byte_program_counter_load_prefetch_scenario(ArmProgramCounterLoadWriteback::Enabled));
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_halfword_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_program_counter_load_prefetch_scenario(arm_signed_halfword_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Disabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_halfword_program_counter_load_fetch_with_writeback_before_a_bios_control_transfer_refill() {
    assert_arm_program_counter_load_prefetch_scenario(arm_signed_halfword_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Enabled,
    ));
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
    assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
        build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(0x0414),
        build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(0x4414),
        arm_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(43, 45),
    );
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
    assert_game_pak_single_control_transfer_prefetch_scenario(GamePakSingleControlTransferPrefetchScenario::ArmBranch);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_branch_immediate_control_transfer() {
    assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario(GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ArmBranch);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_branch_with_link_control_transfer() {
    assert_game_pak_single_control_transfer_prefetch_scenario(GamePakSingleControlTransferPrefetchScenario::ArmBranchWithLink);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_branch_with_link_control_transfer() {
    assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario(GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ArmBranchWithLink);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_register_move_program_counter_control_transfer() {
    assert_game_pak_single_control_transfer_prefetch_scenario(GamePakSingleControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_register_move_program_counter_control_transfer() {
    assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario(
        GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_branch_exchange_control_transfer_when_switching_to_thumb_mode() {
    assert_game_pak_single_control_transfer_prefetch_scenario(GamePakSingleControlTransferPrefetchScenario::ArmBranchExchangeToThumb);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_branch_exchange_control_transfer_when_switching_to_thumb_mode() {
    assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario(GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ArmBranchExchangeToThumb);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_unconditional_branch_control_transfer() {
    assert_game_pak_single_control_transfer_prefetch_scenario(GamePakSingleControlTransferPrefetchScenario::ThumbBranch);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_unconditional_branch_control_transfer() {
    assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario(GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ThumbBranch);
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
    assert_game_pak_single_control_transfer_prefetch_scenario(GamePakSingleControlTransferPrefetchScenario::ThumbHighRegisterMoveProgramCounter);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_high_register_move_program_counter_control_transfer() {
    assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario(
        GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ThumbHighRegisterMoveProgramCounter,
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
    assert_block_transfer_program_counter_control_transfer_prefetch_behavior(
        build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(0x0414),
        build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(0x4414),
        thumb_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(31, 31),
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_branch_exchange_control_transfer_when_switching_to_arm_mode() {
    assert_game_pak_single_control_transfer_prefetch_scenario(GamePakSingleControlTransferPrefetchScenario::ThumbBranchExchangeToArm);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_branch_exchange_control_transfer_when_switching_to_arm_mode() {
    assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario(GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ThumbBranchExchangeToArm);
}
