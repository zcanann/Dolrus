use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::GameCubeMachine;

use super::test_support::{STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_standard_gamecube_load_report, transition_machine_to_main_dol_ready};

#[test]
fn materializes_a_cpu_owned_gekko_execution_state_after_main_dol_staging() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(5, 0x1234_5678)
        .unwrap();
    execution_state.set_condition_register(0x4000_2000);
    execution_state.set_count_register(0x1357_9BDF);
    machine.capture_main_dol_execution_state(&execution_state);

    let captured_boot_state = machine.gekko_boot_state();
    let recaptured_execution_state = machine.read_main_dol_execution_state().unwrap();

    assert_eq!(
        captured_boot_state.machine_state_register(),
        MachineStateRegister::new(PowerPcPrivilegeLevel::Supervisor, false, false)
    );
    assert_eq!(captured_boot_state.general_purpose_register(5).unwrap(), 0x1234_5678);
    assert_eq!(captured_boot_state.condition_register(), 0x4000_2000);
    assert_eq!(captured_boot_state.count_register(), 0x1357_9BDF);
    assert_eq!(captured_boot_state.link_register(), 0);
    assert_eq!(captured_boot_state.program_counter(), 0x8000_3100);
    assert_eq!(recaptured_execution_state.general_purpose_register(5).unwrap(), 0x1234_5678);
    assert_eq!(recaptured_execution_state.condition_register(), 0x4000_2000);
    assert_eq!(recaptured_execution_state.count_register(), 0x1357_9BDF);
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
    assert_eq!(execution_state.condition_register(), 0);
    assert_eq!(execution_state.count_register(), 0);
    assert_eq!(execution_state.link_register(), 0);
    assert_eq!(execution_state.program_counter(), 0x8000_3100);
}

#[test]
fn rejects_reading_the_main_dol_execution_state_before_the_main_dol_is_ready() {
    let load_report = build_standard_gamecube_load_report();
    let machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let execution_state_error = machine.read_main_dol_execution_state().unwrap_err();

    assert_eq!(
        execution_state_error.message(),
        "gamecube machine gekko launch state requires the main-dol-ready phase but the current phase is entry"
    );
}

#[test]
fn rejects_reading_the_main_dol_execution_state_after_a_staged_section_byte_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let main_dol_image = load_report.main_dol_image();
    let section_address = main_dol_image.sections()[0].load_address();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u8(section_address, 0xA5).unwrap();

    let execution_state_error = machine.read_main_dol_execution_state().unwrap_err();

    assert_eq!(
        execution_state_error.message(),
        format!("gamecube machine staged main DOL section byte at 0x{section_address:08X} has 0xA5 but the retained typed image has 0x7D")
    );
}

#[test]
fn rejects_reading_the_main_dol_execution_state_after_the_staged_bss_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let main_dol_image = load_report.main_dol_image();
    let bss_start_address = main_dol_image.bss_start_address();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u8(bss_start_address, 0xA5).unwrap();

    let execution_state_error = machine.read_main_dol_execution_state().unwrap_err();

    assert_eq!(
        execution_state_error.message(),
        format!("gamecube machine staged main DOL bss byte at 0x{bss_start_address:08X} has 0xA5 instead of 0x00")
    );
}
