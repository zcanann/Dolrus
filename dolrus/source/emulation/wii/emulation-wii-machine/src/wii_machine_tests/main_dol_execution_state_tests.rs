use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::WiiMachine;

use super::test_support::{STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_standard_wii_load_report, transition_machine_to_main_dol_ready};

#[test]
fn materializes_a_cpu_owned_broadway_execution_state_after_main_dol_staging() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);

    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(3, 0x8000_3200)
        .unwrap();
    execution_state.set_link_register(0x9000_0000);
    execution_state.set_program_counter(0x8000_3200);
    execution_state.set_machine_state_register(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true));

    assert_eq!(execution_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8000_3200);
    assert_eq!(execution_state.link_register(), 0x9000_0000);
    assert_eq!(execution_state.program_counter(), 0x8000_3200);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true)
    );

    let launch_state = machine.read_main_dol_launch_state().unwrap();
    assert_eq!(launch_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(launch_state.link_register(), 0);
    assert_eq!(launch_state.program_counter(), 0x8000_3100);
    assert_eq!(
        launch_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
}

#[test]
fn boots_to_a_cpu_owned_broadway_execution_state_in_one_call() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let execution_state = machine
        .boot_main_dol_execution_state_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert_eq!(execution_state.general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(execution_state.link_register(), 0);
    assert_eq!(execution_state.program_counter(), 0x8000_3100);
    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
}

#[test]
fn rejects_reading_the_main_dol_execution_state_before_the_main_dol_is_ready() {
    let load_report = build_standard_wii_load_report();
    let machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let execution_state_error = machine.read_main_dol_execution_state().unwrap_err();

    assert_eq!(
        execution_state_error.message(),
        "wii machine broadway launch state requires the main-dol-ready phase but the current phase is entry"
    );
}
