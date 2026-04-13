use crate::{WiiMachine, WiiMachineApploaderTransferRequest};

use super::test_support::{build_standard_wii_load_report, seed_apploader_transfer_request};

#[test]
fn rejects_transfer_requests_that_overlap_the_apploader_callback_table() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    seed_apploader_transfer_request(&mut machine, WiiMachineApploaderTransferRequest::new(0x8000_4000, 0x20, 0x1C00));

    let transfer_error = machine
        .satisfy_apploader_transfer_request_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        transfer_error.message(),
        "wii machine apploader transfer payload load range 0x80004000..0x80004020 overlaps wii apploader callback table reservation 0x80004000..0x8000400C"
    );
}

#[test]
fn rejects_transfer_requests_that_overlap_the_reserved_fst_window() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    seed_apploader_transfer_request(&mut machine, WiiMachineApploaderTransferRequest::new(0x817F_F700, 0x20, 0x1C00));

    let transfer_error = machine
        .satisfy_apploader_transfer_request_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        transfer_error.message(),
        "wii machine apploader transfer payload load range 0x817FF700..0x817FF720 overlaps wii bootstrap FST reservation reservation 0x817FF700..0x81800000"
    );
}
