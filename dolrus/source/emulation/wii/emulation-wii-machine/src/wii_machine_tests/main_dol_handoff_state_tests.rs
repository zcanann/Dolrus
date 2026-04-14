use crate::{WiiMachine, WiiMachineApploaderPhase, WiiMachineMainDolHandoffState};
use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use super::test_support::{build_standard_wii_load_report, transition_machine_to_boot_dol, transition_machine_to_main_dol_ready};

#[test]
fn exposes_a_typed_main_dol_handoff_state_before_payload_staging_finishes() {
    let load_report = build_standard_wii_load_report();
    let main_dol_image = load_report.main_dol_image().unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_boot_dol(&mut machine, &load_report);

    assert_eq!(
        machine.read_main_dol_handoff_state().unwrap(),
        WiiMachineMainDolHandoffState::new(
            WiiMachineApploaderPhase::BootDol,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            main_dol_image.entry_point_address(),
        )
    );
}

#[test]
fn exposes_a_typed_main_dol_handoff_state_after_payload_staging_finishes() {
    let load_report = build_standard_wii_load_report();
    let main_dol_image = load_report.main_dol_image().unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    assert_eq!(
        machine.read_main_dol_handoff_state().unwrap(),
        WiiMachineMainDolHandoffState::new(
            WiiMachineApploaderPhase::MainDolReady,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            main_dol_image.entry_point_address(),
        )
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_before_the_boundary_is_active() {
    let load_report = build_standard_wii_load_report();
    let machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine main DOL handoff state requires the boot-dol or main-dol-ready phase but the current phase is entry"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_after_the_entry_point_register_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(3, 0x8000_3400)
        .unwrap();
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine broadway main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_after_the_program_counter_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state.set_program_counter(0x8000_3400);
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine broadway main DOL handoff program counter has 0x80003400 instead of the staged entry point 0x80003100"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_after_the_link_register_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state.set_link_register(0x8123_4567);
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine broadway main DOL handoff link register has 0x81234567 instead of 0x00000000"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_when_a_completed_return_value_remains_exposed() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine
        .recapture_broadway_boot_execution_state_for_test(true)
        .unwrap();

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine broadway main DOL handoff must not expose a completed call return value after the apploader close result has been consumed"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_after_the_machine_state_register_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine
        .recapture_broadway_boot_execution_state_with_machine_state_register_for_test(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true), false)
        .unwrap();

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine broadway main DOL handoff machine state register has privilege level user with instruction relocation enabled=true and data relocation enabled=true instead of privilege level supervisor with instruction relocation enabled=false and data relocation enabled=false"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_after_the_stack_pointer_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(1, 0x816F_FFE0)
        .unwrap();
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine broadway main DOL handoff r1 has 0x816FFFE0 instead of 0x816FFFF0"
    );
}
