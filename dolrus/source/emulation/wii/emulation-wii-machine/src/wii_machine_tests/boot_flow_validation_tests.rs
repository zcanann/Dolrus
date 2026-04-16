use crate::{WiiMachine, WiiMachineApploaderTransferRequest};

use super::test_support::{build_standard_wii_load_report, seed_apploader_transfer_request};

#[test]
fn rejects_apploader_transfer_requests_that_extend_past_the_partition_image() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    seed_apploader_transfer_request(&mut machine, WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x20, 0xFFFC));

    let transfer_error = machine
        .satisfy_apploader_transfer_request_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        transfer_error.message(),
        "wii partition data image byte range 262128..262160 exceeds the logical partition data size 262144"
    );
}
