use super::game_pak_prefetch_test_support::{
    ArmProgramCounterLoadWriteback, GamePakBlockTransferControlTransferPrefetchScenario, GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario,
    GamePakRom0ToRom1SingleControlTransferPrefetchScenario, GamePakRom0ToRom1StatusRestoringControlTransferPrefetchScenario,
    GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario, GamePakRom1ToRom2SingleControlTransferPrefetchScenario,
    GamePakRom1ToRom2StatusRestoringControlTransferPrefetchScenario, GamePakSingleControlTransferPrefetchScenario,
    GamePakStatusRestoringControlTransferPrefetchScenario, arm_halfword_program_counter_load_prefetch_scenario,
    arm_rom0_to_rom1_halfword_program_counter_load_prefetch_scenario, arm_rom0_to_rom1_signed_byte_program_counter_load_prefetch_scenario,
    arm_rom0_to_rom1_signed_halfword_program_counter_load_prefetch_scenario, arm_rom0_to_rom1_single_data_transfer_program_counter_load_prefetch_scenario,
    arm_rom1_to_rom2_halfword_program_counter_load_prefetch_scenario, arm_rom1_to_rom2_signed_byte_program_counter_load_prefetch_scenario,
    arm_rom1_to_rom2_signed_halfword_program_counter_load_prefetch_scenario, arm_rom1_to_rom2_single_data_transfer_program_counter_load_prefetch_scenario,
    arm_signed_byte_program_counter_load_prefetch_scenario, arm_signed_halfword_program_counter_load_prefetch_scenario,
    arm_single_data_transfer_program_counter_load_prefetch_scenario, assert_arm_load_multiple_branch_exchange_to_thumb_prefetch_behavior,
    assert_arm_program_counter_load_prefetch_scenario, assert_arm_rom0_to_rom1_load_multiple_branch_exchange_to_thumb_prefetch_behavior,
    assert_arm_rom0_to_rom1_special_load_multiple_branch_exchange_to_thumb_prefetch_behavior,
    assert_arm_rom1_to_rom2_load_multiple_branch_exchange_to_thumb_prefetch_behavior,
    assert_arm_rom1_to_rom2_special_load_multiple_branch_exchange_to_thumb_prefetch_behavior,
    assert_arm_special_load_multiple_branch_exchange_to_thumb_prefetch_behavior,
    assert_game_pak_block_transfer_program_counter_control_transfer_prefetch_scenario,
    assert_game_pak_rom0_to_rom1_block_transfer_program_counter_control_transfer_prefetch_scenario,
    assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario,
    assert_game_pak_rom0_to_rom1_status_restoring_program_counter_control_transfer_prefetch_scenario,
    assert_game_pak_rom0_to_rom1_thumb_branch_with_link_control_transfer_prefetch_scenario,
    assert_game_pak_rom1_to_rom2_block_transfer_program_counter_control_transfer_prefetch_scenario,
    assert_game_pak_rom1_to_rom2_single_control_transfer_prefetch_scenario,
    assert_game_pak_rom1_to_rom2_status_restoring_program_counter_control_transfer_prefetch_scenario,
    assert_game_pak_rom1_to_rom2_thumb_branch_with_link_control_transfer_prefetch_scenario, assert_game_pak_single_control_transfer_prefetch_scenario,
    assert_game_pak_status_restoring_program_counter_control_transfer_prefetch_scenario,
    assert_game_pak_thumb_branch_with_link_control_transfer_prefetch_scenario, assert_thumb_load_multiple_branch_exchange_to_arm_prefetch_behavior,
    assert_thumb_rom0_to_rom1_load_multiple_branch_exchange_to_arm_prefetch_behavior,
    assert_thumb_rom1_to_rom2_load_multiple_branch_exchange_to_arm_prefetch_behavior,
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
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_single_data_transfer_program_counter_control_transfer() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom1_to_rom2_single_data_transfer_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Disabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_single_data_transfer_program_counter_control_transfer_with_writeback() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom1_to_rom2_single_data_transfer_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Enabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_halfword_program_counter_control_transfer_to_bios() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom1_to_rom2_halfword_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Disabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_halfword_program_counter_control_transfer_to_bios_with_writeback() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom1_to_rom2_halfword_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Enabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_signed_byte_program_counter_control_transfer_to_bios() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom1_to_rom2_signed_byte_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Disabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_signed_byte_program_counter_control_transfer_to_bios_with_writeback() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom1_to_rom2_signed_byte_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Enabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_signed_halfword_program_counter_control_transfer_to_bios() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom1_to_rom2_signed_halfword_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadWriteback::Disabled,
    ));
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_signed_halfword_program_counter_control_transfer_to_bios_with_writeback() {
    assert_arm_program_counter_load_prefetch_scenario(arm_rom1_to_rom2_signed_halfword_program_counter_load_prefetch_scenario(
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
    assert_game_pak_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakBlockTransferControlTransferPrefetchScenario::ArmLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_empty_load_multiple_program_counter_control_transfer() {
    assert_game_pak_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakBlockTransferControlTransferPrefetchScenario::ArmEmptyLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_empty_special_load_multiple_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakBlockTransferControlTransferPrefetchScenario::ArmEmptySpecialLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_empty_load_multiple_control_transfer() {
    assert_game_pak_rom0_to_rom1_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ArmEmptyLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_empty_special_load_multiple_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_rom0_to_rom1_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ArmEmptySpecialLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_load_multiple_program_counter_control_transfer() {
    assert_game_pak_rom0_to_rom1_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ArmLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_empty_load_multiple_control_transfer() {
    assert_game_pak_rom1_to_rom2_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ArmEmptyLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_empty_special_load_multiple_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_rom1_to_rom2_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ArmEmptySpecialLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_load_multiple_program_counter_control_transfer() {
    assert_game_pak_rom1_to_rom2_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ArmLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_special_load_multiple_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakBlockTransferControlTransferPrefetchScenario::ArmSpecialLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_special_load_multiple_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_rom0_to_rom1_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ArmSpecialLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_special_load_multiple_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_rom1_to_rom2_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ArmSpecialLoadMultipleProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_status_restoring_register_move_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_status_restoring_program_counter_control_transfer_prefetch_scenario(
        GamePakStatusRestoringControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_status_restoring_register_move_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_rom0_to_rom1_status_restoring_program_counter_control_transfer_prefetch_scenario(
        GamePakRom0ToRom1StatusRestoringControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_status_restoring_immediate_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_rom0_to_rom1_status_restoring_program_counter_control_transfer_prefetch_scenario(
        GamePakRom0ToRom1StatusRestoringControlTransferPrefetchScenario::ArmImmediateProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_status_restoring_register_move_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_rom1_to_rom2_status_restoring_program_counter_control_transfer_prefetch_scenario(
        GamePakRom1ToRom2StatusRestoringControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_status_restoring_immediate_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_status_restoring_program_counter_control_transfer_prefetch_scenario(
        GamePakStatusRestoringControlTransferPrefetchScenario::ArmImmediateProgramCounter,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_status_restoring_immediate_program_counter_control_transfer_when_restoring_thumb_mode() {
    assert_game_pak_rom1_to_rom2_status_restoring_program_counter_control_transfer_prefetch_scenario(
        GamePakRom1ToRom2StatusRestoringControlTransferPrefetchScenario::ArmImmediateProgramCounter,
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
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_branch_immediate_control_transfer() {
    assert_game_pak_rom1_to_rom2_single_control_transfer_prefetch_scenario(GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ArmBranch);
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
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_branch_with_link_control_transfer() {
    assert_game_pak_rom1_to_rom2_single_control_transfer_prefetch_scenario(GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ArmBranchWithLink);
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
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_register_move_program_counter_control_transfer() {
    assert_game_pak_rom1_to_rom2_single_control_transfer_prefetch_scenario(
        GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ArmRegisterMoveProgramCounter,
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
fn arm_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_branch_exchange_control_transfer_when_switching_to_thumb_mode() {
    assert_game_pak_rom1_to_rom2_single_control_transfer_prefetch_scenario(GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ArmBranchExchangeToThumb);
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
fn thumb_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_unconditional_branch_control_transfer() {
    assert_game_pak_rom1_to_rom2_single_control_transfer_prefetch_scenario(GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ThumbBranch);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_branch_with_link_control_transfer() {
    assert_game_pak_thumb_branch_with_link_control_transfer_prefetch_scenario();
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_branch_with_link_control_transfer() {
    assert_game_pak_rom0_to_rom1_thumb_branch_with_link_control_transfer_prefetch_scenario();
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_branch_with_link_control_transfer() {
    assert_game_pak_rom1_to_rom2_thumb_branch_with_link_control_transfer_prefetch_scenario();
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
fn thumb_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_high_register_move_program_counter_control_transfer() {
    assert_game_pak_rom1_to_rom2_single_control_transfer_prefetch_scenario(
        GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ThumbHighRegisterMoveProgramCounter,
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_pop_program_counter_control_transfer() {
    assert_game_pak_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakBlockTransferControlTransferPrefetchScenario::ThumbPopProgramCounter,
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_empty_load_multiple_program_counter_control_transfer() {
    assert_game_pak_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakBlockTransferControlTransferPrefetchScenario::ThumbEmptyLoadMultipleProgramCounter,
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_pop_program_counter_control_transfer() {
    assert_game_pak_rom0_to_rom1_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ThumbPopProgramCounter,
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_pop_program_counter_control_transfer() {
    assert_game_pak_rom1_to_rom2_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ThumbPopProgramCounter,
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_empty_load_multiple_control_transfer() {
    assert_game_pak_rom0_to_rom1_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario::ThumbEmptyLoadMultipleProgramCounter,
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_empty_load_multiple_control_transfer() {
    assert_game_pak_rom1_to_rom2_block_transfer_program_counter_control_transfer_prefetch_scenario(
        GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario::ThumbEmptyLoadMultipleProgramCounter,
    );
}

#[test]
fn thumb_game_pak_prefetch_rebuilt_by_load_multiple_is_flushed_by_a_following_branch_exchange_to_arm_mode() {
    assert_thumb_load_multiple_branch_exchange_to_arm_prefetch_behavior();
}

#[test]
fn arm_game_pak_prefetch_rebuilt_by_load_multiple_is_flushed_by_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_load_multiple_branch_exchange_to_thumb_prefetch_behavior();
}

#[test]
fn arm_game_pak_prefetch_rebuilt_by_special_load_multiple_is_flushed_by_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_special_load_multiple_branch_exchange_to_thumb_prefetch_behavior();
}

#[test]
fn thumb_game_pak_prefetch_rebuilt_by_rom0_to_rom1_load_multiple_is_flushed_by_a_following_branch_exchange_to_arm_mode() {
    assert_thumb_rom0_to_rom1_load_multiple_branch_exchange_to_arm_prefetch_behavior();
}

#[test]
fn arm_game_pak_prefetch_rebuilt_by_rom0_to_rom1_load_multiple_is_flushed_by_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_rom0_to_rom1_load_multiple_branch_exchange_to_thumb_prefetch_behavior();
}

#[test]
fn arm_game_pak_prefetch_rebuilt_by_rom0_to_rom1_special_load_multiple_is_flushed_by_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_rom0_to_rom1_special_load_multiple_branch_exchange_to_thumb_prefetch_behavior();
}

#[test]
fn thumb_game_pak_prefetch_rebuilt_by_rom1_to_rom2_load_multiple_is_flushed_by_a_following_branch_exchange_to_arm_mode() {
    assert_thumb_rom1_to_rom2_load_multiple_branch_exchange_to_arm_prefetch_behavior();
}

#[test]
fn arm_game_pak_prefetch_rebuilt_by_rom1_to_rom2_load_multiple_is_flushed_by_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_rom1_to_rom2_load_multiple_branch_exchange_to_thumb_prefetch_behavior();
}

#[test]
fn arm_game_pak_prefetch_rebuilt_by_rom1_to_rom2_special_load_multiple_is_flushed_by_a_following_branch_exchange_to_thumb_mode() {
    assert_arm_rom1_to_rom2_special_load_multiple_branch_exchange_to_thumb_prefetch_behavior();
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_branch_exchange_control_transfer_when_switching_to_arm_mode() {
    assert_game_pak_single_control_transfer_prefetch_scenario(GamePakSingleControlTransferPrefetchScenario::ThumbBranchExchangeToArm);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom0_to_rom1_branch_exchange_control_transfer_when_switching_to_arm_mode() {
    assert_game_pak_rom0_to_rom1_single_control_transfer_prefetch_scenario(GamePakRom0ToRom1SingleControlTransferPrefetchScenario::ThumbBranchExchangeToArm);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_rom1_to_rom2_branch_exchange_control_transfer_when_switching_to_arm_mode() {
    assert_game_pak_rom1_to_rom2_single_control_transfer_prefetch_scenario(GamePakRom1ToRom2SingleControlTransferPrefetchScenario::ThumbBranchExchangeToArm);
}
