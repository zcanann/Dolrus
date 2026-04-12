use crate::{WiiMachine, WiiMachineApploaderPhase};

use super::test_support::{build_standard_wii_load_report, sample_main_dol_text_section_bytes, transition_machine_to_boot_dol};

#[test]
fn stages_the_typed_main_dol_into_mem1_after_the_close_callback_returns() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_boot_dol(&mut machine, &load_report, 0x8000_3100);

    machine.stage_main_dol_from_load_report(&load_report).unwrap();

    assert_eq!(machine.broadway_boot_state().apploader_phase(), WiiMachineApploaderPhase::MainDolReady);
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8000_3100);
    assert_eq!(machine.read_main_ram_bytes(0x8000_3100, 0x28).unwrap(), &sample_main_dol_text_section_bytes());
    assert_eq!(machine.read_main_ram_bytes(0x8000_3200, 6).unwrap(), &[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
    assert_eq!(machine.read_main_ram_bytes(0x8000_3300, 0x20).unwrap(), &[0; 0x20]);
}

#[test]
fn rejects_staging_a_main_dol_when_the_close_callback_entry_point_disagrees_with_the_typed_image() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_boot_dol(&mut machine, &load_report, 0x8000_3400);

    let stage_error = machine
        .stage_main_dol_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        stage_error.message(),
        "wii machine boot-dol entry point 0x80003400 does not match the typed main DOL entry point 0x80003100"
    );
}

#[test]
fn rejects_restaging_the_main_dol_after_the_post_apploader_launch_boundary_is_ready() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_boot_dol(&mut machine, &load_report, 0x8000_3100);
    machine.stage_main_dol_from_load_report(&load_report).unwrap();

    let stage_error = machine
        .stage_main_dol_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        stage_error.message(),
        "wii machine can only stage the main DOL during the boot-dol phase but the current phase is main-dol-ready"
    );
}
