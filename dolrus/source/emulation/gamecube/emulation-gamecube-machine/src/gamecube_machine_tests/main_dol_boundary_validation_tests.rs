use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::GameCubeMachine;

use super::test_support::{build_standard_gamecube_load_report, transition_machine_to_main_dol_ready};

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_the_report_stub_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u32(0x8130_0000, 0x6000_0000).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "gamecube machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_a_staged_section_byte_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let main_dol_image = load_report.main_dol_image();
    let section_address = main_dol_image.sections()[0].load_address();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u8(section_address, 0xA5).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        format!("gamecube machine staged main DOL section byte at 0x{section_address:08X} has 0xA5 but the retained typed image has 0x7D")
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_the_staged_bss_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let main_dol_image = load_report.main_dol_image();
    let bss_start_address = main_dol_image.bss_start_address();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u8(bss_start_address, 0xA5).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        format!("gamecube machine staged main DOL bss byte at 0x{bss_start_address:08X} has 0xA5 instead of 0x00")
    );
}

#[test]
fn rejects_reading_typed_main_dol_boundary_state_after_a_completed_return_value_reappears() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let execution_state = machine.read_main_dol_execution_state().unwrap();
    machine.capture_gekko_boot_execution_state_for_test(&execution_state, true);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();
    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff must not expose a completed call return value after the apploader close result has been consumed"
    );
    assert_eq!(
        launch_error.message(),
        "gamecube machine gekko main DOL handoff must not expose a completed call return value after the apploader close result has been consumed"
    );
}

#[test]
fn rejects_reading_typed_main_dol_boundary_state_after_the_machine_state_register_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state.set_machine_state_register(MachineStateRegister::new(PowerPcPrivilegeLevel::User, true, true));
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();
    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff machine state register has privilege level user with instruction relocation enabled=true and data relocation enabled=true instead of privilege level supervisor with instruction relocation enabled=false and data relocation enabled=false"
    );
    assert_eq!(
        launch_error.message(),
        "gamecube machine gekko main DOL handoff machine state register has privilege level user with instruction relocation enabled=true and data relocation enabled=true instead of privilege level supervisor with instruction relocation enabled=false and data relocation enabled=false"
    );
}

#[test]
fn rejects_reading_typed_main_dol_boundary_state_after_the_direct_boot_stack_pointer_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(1, 0x816F_FFE0)
        .unwrap();
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();
    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff r1 has 0x816FFFE0 instead of the retained bootstrap stack pointer 0x816FFFF0"
    );
    assert_eq!(
        launch_error.message(),
        "gamecube machine gekko main DOL handoff r1 has 0x816FFFE0 instead of the retained bootstrap stack pointer 0x816FFFF0"
    );
}

#[test]
fn rejects_reading_typed_main_dol_boundary_state_after_the_entry_point_drifts() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    let mut execution_state = machine.read_main_dol_execution_state().unwrap();
    execution_state
        .set_general_purpose_register(3, 0x8000_3400)
        .unwrap();
    execution_state.set_program_counter(0x8000_3400);
    machine.capture_main_dol_execution_state(&execution_state);

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();
    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine gekko main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
    );
    assert_eq!(
        launch_error.message(),
        "gamecube machine gekko main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
    );
}
