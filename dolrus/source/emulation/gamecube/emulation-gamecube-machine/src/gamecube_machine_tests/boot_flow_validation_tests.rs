use crate::{GameCubeMachine, GameCubeMachineApploaderTransferRequest};

use super::test_support::{
    STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT, build_gamecube_load_report_with_ipl, build_standard_gamecube_load_report,
    seed_apploader_transfer_request,
};

#[test]
fn rejects_booting_the_main_dol_from_the_ipl_phase() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let boot_error = machine
        .boot_main_dol_from_load_report(&load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap_err();

    assert_eq!(
        boot_error.message(),
        "gamecube machine can only boot the main DOL from the entry phase but the current phase is ipl"
    );
}

#[test]
fn rejects_beginning_the_apploader_entry_handoff_outside_the_ipl_phase() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();

    let handoff_error = machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        handoff_error.message(),
        "gamecube machine can only begin the apploader entry handoff from the ipl phase but the current phase is entry"
    );
}

#[test]
fn rejects_apploader_transfer_requests_that_extend_past_the_disc_image() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    seed_apploader_transfer_request(&mut machine, GameCubeMachineApploaderTransferRequest::new(0x8000_3100, 0x20, 0x1139));

    let transfer_error = machine
        .satisfy_apploader_transfer_request_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        transfer_error.message(),
        "gamecube optical disc image byte range 17636..17668 exceeds the disc size 17664"
    );
}
