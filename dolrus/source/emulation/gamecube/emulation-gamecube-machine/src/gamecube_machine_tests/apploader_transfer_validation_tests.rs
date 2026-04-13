use crate::{GameCubeMachine, GameCubeMachineApploaderTransferRequest};

use super::test_support::{build_gamecube_load_report_with_ipl, build_standard_gamecube_load_report, seed_apploader_transfer_request};

#[test]
fn rejects_transfer_requests_that_overlap_the_retained_apploader_report_surface() {
    let load_report = build_standard_gamecube_load_report();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    seed_apploader_transfer_request(&mut machine, GameCubeMachineApploaderTransferRequest::new(0x8130_0000, 0x20, 0x0C00));

    let transfer_error = machine
        .satisfy_apploader_transfer_request_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        transfer_error.message(),
        "gamecube machine apploader transfer payload load range 0x81300000..0x81300020 overlaps retained apploader report surface reservation 0x81300000..0x81300010"
    );
}

#[test]
fn rejects_ipl_boot_transfer_requests_that_overlap_retained_boot_header_state() {
    let load_report = build_gamecube_load_report_with_ipl();
    let mut machine = GameCubeMachine::from_program_load_report(&load_report).unwrap();
    machine
        .begin_apploader_entry_from_ipl_load_report(&load_report)
        .unwrap();
    seed_apploader_transfer_request(&mut machine, GameCubeMachineApploaderTransferRequest::new(0x8000_0000, 0x20, 0x0C00));

    let transfer_error = machine
        .satisfy_apploader_transfer_request_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        transfer_error.message(),
        "gamecube machine apploader transfer payload load range 0x80000000..0x80000020 overlaps retained IPL boot header reservation 0x80000000..0x80000020"
    );
}
