use emulation_powerpc_core::MachineStateRegister;

use crate::{GameCubeMachine, GameCubeMachineGekkoBootPhase};

use super::test_support::{
    STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_gamecube_load_report_with_ipl, build_standard_gamecube_load_report, expected_ipl_bootstrap_bytes,
};

#[test]
fn stages_the_ipl_bootstrap_image_and_seeds_the_gekko_for_bs2() {
    let load_report = build_gamecube_load_report_with_ipl();
    let ipl_image = load_report.ipl_image().unwrap();
    let ipl_bootstrap_image = load_report.ipl_bootstrap_image().unwrap();
    let machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    assert_eq!(ipl_image.load_metadata().source_path().as_str(), "firmware/gc-ipl.bin");
    assert_eq!(ipl_image.byte_count(), 0x200);
    assert_eq!(ipl_bootstrap_image.load_address(), 0x8130_0000);
    assert_eq!(ipl_bootstrap_image.entry_point_address(), 0x8130_0000);
    assert_eq!(ipl_bootstrap_image.byte_count(), 0x100);
    assert_eq!(ipl_bootstrap_image.bytes(), expected_ipl_bootstrap_bytes());
    assert_eq!(
        machine
            .read_main_ram_bytes(ipl_bootstrap_image.load_address(), ipl_bootstrap_image.byte_count())
            .unwrap(),
        ipl_bootstrap_image.bytes()
    );
    assert_eq!(machine.gekko_boot_state().boot_phase(), GameCubeMachineGekkoBootPhase::Ipl);
    assert_eq!(machine.gekko_boot_state().program_counter(), 0x8130_0000);
    assert_eq!(machine.gekko_boot_state().link_register(), 0);
    assert_eq!(
        machine.gekko_boot_state().machine_state_register(),
        MachineStateRegister::new(
            load_report
                .cpu_model()
                .default_machine_state_register
                .privilege_level,
            false,
            false
        )
    );
}

#[test]
fn begins_the_apploader_entry_handoff_after_ipl_boot() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_image = load_report.apploader_bootstrap_image();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();

    machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap();

    assert_eq!(
        machine
            .read_main_ram_bytes(apploader_bootstrap_image.load_address(), apploader_bootstrap_image.byte_count())
            .unwrap(),
        apploader_bootstrap_image.bytes()
    );
    assert_eq!(machine.gekko_boot_state().boot_phase(), GameCubeMachineGekkoBootPhase::Entry);
    assert_eq!(machine.gekko_boot_state().program_counter(), apploader_bootstrap_image.entry_point_address());
    assert_eq!(machine.gekko_boot_state().general_purpose_register(1).unwrap(), 0x815E_DCA8);
    assert_eq!(machine.gekko_boot_state().general_purpose_register(2).unwrap(), 0x814B_5B20);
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
    assert_eq!(machine.gekko_boot_state().general_purpose_register(13).unwrap(), 0x814B_4FC0);
    assert_eq!(
        machine.read_main_ram_bytes(0x8000_0000, 0x20).unwrap(),
        &[
            b'G', b'Z', b'L', b'E', b'0', b'1', 1, 2, 1, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xC2, 0x33, 0x9F, 0x3D,
        ]
    );
    assert_eq!(
        machine.read_main_ram_bytes(0x817F_DF80, 0x10).unwrap(),
        &[
            0x00, 0x00, 0x00, 0x20, 0x01, 0x80, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x01
        ]
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.report_stub_address())
            .unwrap(),
        0x4E80_0020
    );
    assert_eq!(
        machine
            .read_apploader_bootstrap_state()
            .unwrap()
            .transfer_request(),
        crate::GameCubeMachineApploaderTransferRequest::new(0, 0, 0)
    );
    for (main_ram_address, expected_word_value) in [
        (0x8000_0020, 0x0D15_EA5E),
        (0x8000_0028, 0x0180_0000),
        (0x8000_002C, 0x1000_0006),
        (0x8000_00CC, 1),
        (0x8000_00D0, 0x0100_0000),
        (0x8000_00F0, 0x0180_0000),
        (0x8000_00F4, 0x817F_DF80),
        (0x8000_00F8, 0x09A7_EC80),
        (0x8000_00FC, 0x1CF7_C580),
        (0x8000_0300, 0x4C00_0064),
        (0x8000_0800, 0x4C00_0064),
        (0x8000_0C00, 0x4C00_0064),
    ] {
        assert_eq!(machine.read_main_ram_u32(main_ram_address).unwrap(), expected_word_value);
    }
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
