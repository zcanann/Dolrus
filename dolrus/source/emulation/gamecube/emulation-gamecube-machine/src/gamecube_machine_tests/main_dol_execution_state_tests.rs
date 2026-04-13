use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::GameCubeMachine;

use super::test_support::{STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_standard_gamecube_load_report};

#[test]
fn materializes_a_cpu_owned_gekko_execution_state_after_main_dol_staging() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state.set_machine_state_register(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true));
    execution_state
        .set_general_purpose_register(5, 0x1234_5678)
        .unwrap();
    execution_state.set_link_register(0x8765_4321);
    execution_state.set_program_counter(0x8000_3200);
    machine.capture_main_dol_execution_state(&execution_state);

    let captured_boot_state = machine.gekko_boot_state();

    assert_eq!(
        captured_boot_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true)
    );
    assert_eq!(captured_boot_state.general_purpose_register(5).unwrap(), 0x1234_5678);
    assert_eq!(captured_boot_state.link_register(), 0x8765_4321);
    assert_eq!(captured_boot_state.program_counter(), 0x8000_3200);
}

#[test]
fn boots_to_a_cpu_owned_gekko_execution_state_in_one_call() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let execution_state = machine
        .boot_main_dol_execution_state_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    assert_eq!(
        execution_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(execution_state.general_purpose_register(3).unwrap(), 0x8000_3100);
    assert_eq!(execution_state.link_register(), 0);
    assert_eq!(execution_state.program_counter(), 0x8000_3100);
}
