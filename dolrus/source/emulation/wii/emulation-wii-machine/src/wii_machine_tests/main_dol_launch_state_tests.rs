use emulation_powerpc_core::PowerPcPrivilegeLevel;
use emulation_wii_loader::{WiiBootstrapDiscPartitionHandoff, WiiBootstrapSystemConfiguration};

use crate::{WiiBootstrapFileSystemTableLayout, WiiMachine, WiiMachineApploaderPhase, WiiMachineMainDolHandoffState};

use super::test_support::{STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_standard_wii_load_report, transition_machine_to_main_dol_ready};

#[test]
fn exposes_a_typed_broadway_launch_state_after_the_main_dol_has_been_staged() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    assert_eq!(
        machine.read_main_dol_handoff_state().unwrap(),
        WiiMachineMainDolHandoffState::new(
            WiiMachineApploaderPhase::MainDolReady,
            load_report.cpu_model().default_machine_state_register,
            0x816F_FFF0,
            0x8000_3100,
        )
    );
    let launch_state = machine.read_main_dol_launch_state().unwrap();

    assert_eq!(launch_state.program_counter(), 0x8000_3100);
    assert_eq!(launch_state.link_register(), 0);
    assert_eq!(launch_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(launch_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(launch_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
    assert_eq!(
        machine.read_bootstrap_file_system_table_layout().unwrap(),
        Some(WiiBootstrapFileSystemTableLayout::new(0x817F_F700, 0x900, 0x900))
    );
    assert_eq!(
        machine.read_bootstrap_disc_partition_handoff().unwrap(),
        WiiBootstrapDiscPartitionHandoff::from_disc_id_bytes_and_partition_word_offset(*b"RMGE01", 0x0001_4000)
    );
    assert_eq!(
        machine.read_bootstrap_system_configuration().unwrap(),
        WiiBootstrapSystemConfiguration::new(
            0x0D15_EA5E,
            1,
            0x0180_0000,
            0x23,
            0,
            1,
            0x8008_F7B8,
            0x8179_B500,
            0x0E7B_E2C0,
            0x2B73_A840,
            0,
            0,
            0xFFFF_FFFF,
            0,
            0,
            0,
            0x8201,
            0x80,
            0x0113,
        )
    );
}

#[test]
fn boots_to_a_typed_broadway_launch_state_in_one_call() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let launch_state = machine
        .boot_main_dol_launch_state_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert_eq!(launch_state.program_counter(), 0x8000_3100);
    assert_eq!(launch_state.link_register(), 0);
    assert_eq!(launch_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(launch_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(launch_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
}

#[test]
fn rejects_reading_the_main_dol_launch_state_before_the_main_dol_is_ready() {
    let load_report = build_standard_wii_load_report();
    let machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let launch_state_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_state_error.message(),
        "wii machine broadway launch state requires the main-dol-ready phase but the current phase is entry"
    );
}

#[test]
fn rejects_reading_the_main_dol_handoff_state_before_the_close_boundary_has_completed() {
    let load_report = build_standard_wii_load_report();
    let machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine main DOL handoff state requires the boot-dol or main-dol-ready phase but the current phase is entry"
    );
}

#[test]
fn rejects_reading_the_main_dol_launch_state_after_the_stack_pointer_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(1, 0x816F_FFE0)
        .unwrap();
    machine.capture_main_dol_execution_state(&execution_state);

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "wii machine broadway main DOL handoff r1 has 0x816FFFE0 instead of 0x816FFFF0"
    );
}

#[test]
fn rejects_reading_the_main_dol_launch_state_after_the_entry_point_register_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(3, 0x8000_3400)
        .unwrap();
    machine.capture_main_dol_execution_state(&execution_state);

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "wii machine broadway main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
    );
}

#[test]
fn rejects_reading_the_main_dol_launch_state_after_the_program_counter_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state.set_program_counter(0x8000_3400);
    machine.capture_main_dol_execution_state(&execution_state);

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "wii machine broadway main DOL handoff program counter has 0x80003400 instead of the staged entry point 0x80003100"
    );
}

#[test]
fn rejects_reading_the_main_dol_launch_state_after_the_link_register_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state.set_link_register(0x8123_4567);
    machine.capture_main_dol_execution_state(&execution_state);

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "wii machine broadway main DOL handoff link register has 0x81234567 instead of 0x00000000"
    );
}

#[test]
fn rejects_reading_the_main_dol_launch_state_when_a_completed_return_value_remains_exposed() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine
        .recapture_broadway_boot_execution_state_for_test(true)
        .unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "wii machine broadway main DOL handoff must not expose a completed call return value after the apploader close result has been consumed"
    );
}

#[test]
fn rejects_reading_the_main_dol_launch_state_after_the_machine_state_register_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine
        .recapture_broadway_boot_execution_state_with_machine_state_register_for_test(
            emulation_powerpc_core::MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true),
            false,
        )
        .unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "wii machine broadway main DOL handoff machine state register has privilege level user with instruction relocation enabled=true and data relocation enabled=true instead of privilege level supervisor with instruction relocation enabled=false and data relocation enabled=false"
    );
}
