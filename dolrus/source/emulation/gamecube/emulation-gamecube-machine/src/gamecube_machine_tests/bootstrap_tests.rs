use crate::{GameCubeMachine, GameCubeMachineGekkoBootPhase};

use super::test_support::{STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_gamecube_load_report_with_ipl, build_standard_gamecube_load_report};

#[test]
fn rejects_ipl_boot_reports_until_the_ipl_boot_path_exists() {
    let load_report = build_gamecube_load_report_with_ipl();

    let bootstrap_error = GameCubeMachine::from_program_load_report(&load_report).unwrap_err();

    assert_eq!(
        bootstrap_error.message(),
        "gamecube machine bootstrap currently supports only optical-disc direct boot and not IPL-then-optical-disc reports"
    );
}

#[test]
fn stages_the_apploader_bootstrap_image_and_seeds_gekko_entry_state() {
    let load_report = build_standard_gamecube_load_report();

    let machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_image = load_report.apploader_bootstrap_image();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();

    assert_eq!(
        machine
            .read_main_ram_bytes(apploader_bootstrap_image.load_address(), apploader_bootstrap_image.byte_count())
            .unwrap(),
        apploader_bootstrap_image.bytes()
    );
    assert_eq!(
        machine.gekko_boot_state().machine_state_register(),
        load_report.cpu_model().default_machine_state_register
    );
    assert_eq!(machine.gekko_boot_state().boot_phase(), GameCubeMachineGekkoBootPhase::Entry);
    assert_eq!(machine.gekko_boot_state().program_counter(), 0x8120_0000);
    assert_eq!(machine.gekko_boot_state().link_register(), 0);
    assert_eq!(machine.gekko_boot_state().general_purpose_register(1).unwrap(), 0x816F_FFF0);
    assert_eq!(
        machine.gekko_boot_state().general_purpose_register(3).unwrap(),
        apploader_bootstrap_surface.init_function_pointer_address()
    );
    assert_eq!(
        machine.gekko_boot_state().general_purpose_register(4).unwrap(),
        apploader_bootstrap_surface.main_function_pointer_address()
    );
    assert_eq!(
        machine.gekko_boot_state().general_purpose_register(5).unwrap(),
        apploader_bootstrap_surface.close_function_pointer_address()
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.init_function_pointer_address())
            .unwrap(),
        0
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.main_function_pointer_address())
            .unwrap(),
        0
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.close_function_pointer_address())
            .unwrap(),
        0
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.report_stub_address())
            .unwrap(),
        0x4E80_0020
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
