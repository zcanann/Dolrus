use super::super::game_pak_prefetch_test_support::{
    GamePakBlockTransferControlTransferPrefetchScenario, GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario,
    GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario, assert_game_pak_block_transfer_program_counter_control_transfer_prefetch_scenario,
    assert_game_pak_rom0_to_rom1_block_transfer_program_counter_control_transfer_prefetch_scenario,
    assert_game_pak_rom1_to_rom2_block_transfer_program_counter_control_transfer_prefetch_scenario,
};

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
