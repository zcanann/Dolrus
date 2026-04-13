use crate::GameCubeMachine;
use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use super::test_support::{
    build_gamecube_load_report_with_ipl, build_standard_gamecube_load_report, transition_machine_to_boot_dol, transition_machine_to_main_dol_ready,
};

#[test]
fn exposes_a_typed_main_dol_handoff_state_before_payload_staging_finishes() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_boot_dol(&mut machine, &load_report);

    let handoff_state = machine.read_main_dol_handoff_state().unwrap();

    assert_eq!(handoff_state.entry_point_address(), 0x8000_3100);
    assert_eq!(handoff_state.stack_pointer_register_value(), 0x816F_FFF0);
    assert_eq!(handoff_state.small_data_area2_base_register_value(), 0);
    assert_eq!(handoff_state.small_data_area_base_register_value(), 0);
    assert!(!handoff_state.payload_is_staged());
}

#[test]
fn preserves_post_ipl_bootstrap_registers_in_the_typed_main_dol_handoff_state() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap();
    transition_machine_to_boot_dol(&mut machine, &load_report);

    let handoff_state = machine.read_main_dol_handoff_state().unwrap();

    assert_eq!(handoff_state.stack_pointer_register_value(), 0x815E_DCA8);
    assert_eq!(handoff_state.small_data_area2_base_register_value(), 0x814B_5B20);
    assert_eq!(handoff_state.small_data_area_base_register_value(), 0x814B_4FC0);
    assert!(!handoff_state.payload_is_staged());
}

#[test]
fn exposes_a_typed_main_dol_handoff_state_after_payload_staging_finishes() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let handoff_state = machine.read_main_dol_handoff_state().unwrap();

    assert_eq!(handoff_state.entry_point_address(), 0x8000_3100);
    assert!(handoff_state.payload_is_staged());
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_before_the_boundary_is_active() {
    let load_report = build_standard_gamecube_load_report();
    let machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine main DOL handoff state requires the boot-dol or main-dol-ready phase but the current phase is entry"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_after_the_entry_point_register_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(3, 0x8000_3400)
        .unwrap();
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_after_the_program_counter_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state.set_program_counter(0x8000_3400);
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff program counter has 0x80003400 instead of the staged entry point 0x80003100"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_after_the_link_register_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state.set_link_register(0x8123_4567);
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff link register has 0x81234567 instead of 0x00000000"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_when_a_completed_return_value_remains_exposed() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let execution_state = machine.read_main_dol_execution_state().unwrap();
    machine.capture_gekko_boot_execution_state_for_test(&execution_state, true);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff must not expose a completed call return value after the apploader close result has been consumed"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_after_the_machine_state_register_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state.set_machine_state_register(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true));
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff machine state register has privilege level user with instruction relocation enabled=true and data relocation enabled=true instead of privilege level supervisor with instruction relocation enabled=false and data relocation enabled=false"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_after_the_direct_boot_stack_pointer_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(1, 0x816F_FFE0)
        .unwrap();
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff r1 has 0x816FFFE0 instead of the retained bootstrap stack pointer 0x816FFFF0"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_after_the_post_ipl_small_data_area2_base_drifts() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap();
    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(2, 0x814B_5B00)
        .unwrap();
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff r2 has 0x814B5B00 instead of the retained bootstrap small data area 2 base 0x814B5B20"
    );
}
