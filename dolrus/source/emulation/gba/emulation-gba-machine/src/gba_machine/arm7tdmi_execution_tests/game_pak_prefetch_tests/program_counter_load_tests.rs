use super::super::game_pak_prefetch_test_support::{
    ArmProgramCounterLoadWriteback, arm_halfword_program_counter_load_prefetch_scenario, arm_rom0_to_rom1_halfword_program_counter_load_prefetch_scenario,
    arm_rom0_to_rom1_signed_byte_program_counter_load_prefetch_scenario, arm_rom0_to_rom1_signed_halfword_program_counter_load_prefetch_scenario,
    arm_rom0_to_rom1_single_data_transfer_program_counter_load_prefetch_scenario, arm_rom1_to_rom2_halfword_program_counter_load_prefetch_scenario,
    arm_rom1_to_rom2_signed_byte_program_counter_load_prefetch_scenario, arm_rom1_to_rom2_signed_halfword_program_counter_load_prefetch_scenario,
    arm_rom1_to_rom2_single_data_transfer_program_counter_load_prefetch_scenario, arm_signed_byte_program_counter_load_prefetch_scenario,
    arm_signed_halfword_program_counter_load_prefetch_scenario, arm_single_data_transfer_program_counter_load_prefetch_scenario,
    assert_arm_program_counter_load_prefetch_scenario,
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
