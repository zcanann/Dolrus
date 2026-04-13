use crate::{WiiMachine, WiiMachineApploaderPhase, WiiMachineMainDolHandoffState};

use super::test_support::{
    STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_standard_wii_load_report, build_wii_load_report_with_apploader_close_return_value,
    transition_machine_to_boot_dol,
};

#[test]
fn stages_the_typed_main_dol_into_mem1_after_the_close_callback_returns() {
    let load_report = build_standard_wii_load_report();
    let main_dol_image = load_report.main_dol_image().unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_boot_dol(&mut machine, &load_report);

    machine.stage_main_dol_from_load_report(&load_report).unwrap();

    assert_eq!(machine.broadway_boot_state().apploader_phase(), WiiMachineApploaderPhase::MainDolReady);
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
            main_dol_image.entry_point_address(),
        )
        .unwrap()
    );
    for section in main_dol_image.sections() {
        assert_eq!(
            machine
                .read_main_ram_bytes(section.load_address(), section.byte_count())
                .unwrap(),
            section.bytes()
        );
    }
    assert_eq!(
        machine
            .read_main_ram_bytes(main_dol_image.bss_start_address(), usize::try_from(main_dol_image.bss_byte_count()).unwrap(),)
            .unwrap(),
        &vec![0; usize::try_from(main_dol_image.bss_byte_count()).unwrap()]
    );
}

#[test]
fn boots_from_apploader_entry_to_the_main_dol_ready_boundary() {
    let load_report = build_standard_wii_load_report();
    let main_dol_image = load_report.main_dol_image().unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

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
            main_dol_image.entry_point_address(),
        )
        .unwrap()
    );
}

#[test]
fn rejects_staging_a_main_dol_when_the_close_callback_entry_point_disagrees_with_the_typed_image() {
    let load_report = build_wii_load_report_with_apploader_close_return_value(0x8000_3400);
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    transition_machine_to_boot_dol(&mut machine, &load_report);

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

    transition_machine_to_boot_dol(&mut machine, &load_report);
    machine.stage_main_dol_from_load_report(&load_report).unwrap();

    let stage_error = machine
        .stage_main_dol_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        stage_error.message(),
        "wii machine can only stage the main DOL during the boot-dol phase but the current phase is main-dol-ready"
    );
}
