use emulation_powerpc_core::{MachineStateRegister, PowerPcPrivilegeLevel};

use crate::WiiMachine;

use super::test_support::{build_standard_wii_load_report, transition_machine_to_main_dol_ready};

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_the_report_stub_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u32(0x8130_0000, 0x6000_0000).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        "wii machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_a_staged_section_word_drifts() {
    let load_report = build_standard_wii_load_report();
    let main_dol_image = load_report.main_dol_image().unwrap();
    let drifted_section = &main_dol_image.sections()[0];
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine
        .write_main_ram_u32(drifted_section.load_address(), 0x6000_0000)
        .unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        format!(
            "wii machine staged main DOL section byte at 0x{:08X} has 0x60 but the retained typed image has 0x{:02X}",
            drifted_section.load_address(),
            drifted_section.bytes()[0]
        )
    );
}

#[test]
fn rejects_reading_typed_main_dol_launch_state_after_the_staged_bss_drifts() {
    let load_report = build_standard_wii_load_report();
    let main_dol_image = load_report.main_dol_image().unwrap();
    let bss_start_address = main_dol_image.bss_start_address();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine.write_main_ram_u8(bss_start_address, 0xA5).unwrap();

    let launch_error = machine.read_main_dol_launch_state().unwrap_err();

    assert_eq!(
        launch_error.message(),
        format!("wii machine staged main DOL bss byte at 0x{bss_start_address:08X} has 0xA5 instead of 0x00")
    );
}

#[test]
fn rejects_reading_a_typed_main_dol_handoff_state_after_a_completed_return_value_reappears() {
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
fn rejects_reading_a_typed_main_dol_handoff_state_after_the_machine_state_register_drifts() {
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
fn rejects_reading_a_typed_main_dol_handoff_state_after_the_entry_point_drifts() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_main_dol_ready(&mut machine, &load_report);
    machine
        .recapture_broadway_boot_execution_state_with_entry_point_for_test(0x8000_3400, false)
        .unwrap();

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine broadway main DOL handoff r3 has 0x80003400 instead of the staged entry point 0x80003100"
    );
}

#[test]
fn rejects_reading_a_typed_main_dol_handoff_state_before_the_main_dol_boundary_is_active() {
    let load_report = build_standard_wii_load_report();
    let machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let handoff_error = machine.read_main_dol_handoff_state().unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "wii machine main DOL handoff state requires the boot-dol or main-dol-ready phase but the current phase is entry"
    );
}
