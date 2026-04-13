use crate::GameCubeMachine;

use super::test_support::{STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_gamecube_load_report_with_ipl, build_standard_gamecube_load_report};

#[test]
fn rejects_ipl_boot_reports_until_the_ipl_boot_path_exists() {
    let load_report = build_gamecube_load_report_with_ipl();
    let ipl_image = load_report.ipl_image().unwrap();

    let bootstrap_error = GameCubeMachine::from_program_load_report(&load_report).unwrap_err();

    assert_eq!(ipl_image.load_metadata().source_path().as_str(), "firmware/gc-ipl.bin");
    assert_eq!(ipl_image.byte_count(), 0x100);
    assert_eq!(ipl_image.bytes(), &[0xFE; 0x100]);
    assert_eq!(
        bootstrap_error.message(),
        "gamecube machine bootstrap currently supports only optical-disc direct boot and not IPL-then-optical-disc reports"
    );
}

#[test]
fn rejects_rebooting_the_one_shot_boot_flow_after_the_machine_is_ready() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    let boot_error = machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap_err();

    assert_eq!(
        boot_error.message(),
        "gamecube machine can only boot the main DOL from the entry phase but the current phase is main-dol-ready"
    );
}
