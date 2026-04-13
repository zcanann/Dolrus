use emulation_powerpc_core::PowerPcPrivilegeLevel;

use crate::GameCubeMachine;

use super::test_support::{STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_standard_gamecube_load_report};

#[test]
fn exposes_a_typed_gekko_launch_state_after_the_main_dol_has_been_staged() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    let launch_state = machine.read_main_dol_launch_state().unwrap();

    assert_eq!(launch_state.program_counter(), 0x8000_3100);
    assert_eq!(launch_state.link_register(), 0);
    assert_eq!(launch_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(launch_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
}

#[test]
fn boots_to_a_typed_gekko_launch_state_in_one_call() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let launch_state = machine
        .boot_main_dol_launch_state_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert_eq!(launch_state.program_counter(), 0x8000_3100);
    assert_eq!(launch_state.link_register(), 0);
    assert_eq!(launch_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(launch_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
}

#[test]
fn rejects_reading_the_main_dol_launch_state_before_the_main_dol_is_ready() {
    let load_report = build_standard_gamecube_load_report();
    let machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let launch_state_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_state_error.message(),
        "gamecube machine gekko launch state requires the main-dol-ready phase but the current phase is entry"
    );
}
