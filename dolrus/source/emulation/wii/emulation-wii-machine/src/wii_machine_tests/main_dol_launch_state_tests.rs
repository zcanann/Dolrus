use emulation_powerpc_core::PowerPcPrivilegeLevel;

use crate::{
    WiiMachine, WiiMachineApploaderPhase, WiiMachineBootstrapDiscPartitionHandoff, WiiMachineBootstrapFileSystemTableLayout,
    WiiMachineBootstrapSystemConfiguration, WiiMachineMainDolHandoffState,
};

use super::test_support::{STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_standard_wii_load_report, transition_machine_to_main_dol_ready};

#[test]
fn exposes_a_typed_broadway_launch_state_after_the_main_dol_has_been_staged() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    assert_eq!(
        machine.read_main_dol_handoff_state().unwrap(),
        WiiMachineMainDolHandoffState::from_boot_state_values(
            WiiMachineApploaderPhase::MainDolReady,
            machine.broadway_boot_state().machine_state_register(),
            machine
                .broadway_boot_state()
                .general_purpose_register(1)
                .unwrap(),
            machine
                .broadway_boot_state()
                .general_purpose_register(3)
                .unwrap(),
            machine.broadway_boot_state().link_register(),
            0x8000_3100,
        )
        .unwrap()
    );
    let launch_state = machine.read_main_dol_launch_state().unwrap();

    assert_eq!(launch_state.program_counter(), 0x8000_3100);
    assert_eq!(launch_state.link_register(), 0);
    assert_eq!(launch_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(launch_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(launch_state.machine_state_register().privilege_level, PowerPcPrivilegeLevel::Supervisor);
    assert_eq!(
        machine.read_bootstrap_file_system_table_layout().unwrap(),
        Some(WiiMachineBootstrapFileSystemTableLayout::new(0x817F_F700, 0x900))
    );
    assert_eq!(
        machine.read_bootstrap_disc_partition_handoff().unwrap(),
        WiiMachineBootstrapDiscPartitionHandoff::new(*b"RMGE01", *b"RMGE", 0x8000_0000, 0, 0x0001_4000)
    );
    assert_eq!(
        machine.read_bootstrap_system_configuration().unwrap(),
        WiiMachineBootstrapSystemConfiguration::from_low_memory_values(
            0x0D15_EA5E,
            1,
            0x0180_0000,
            0x23,
            0,
            1,
            0x8008_F7B8,
            0x0180_0000,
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
        .unwrap()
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
