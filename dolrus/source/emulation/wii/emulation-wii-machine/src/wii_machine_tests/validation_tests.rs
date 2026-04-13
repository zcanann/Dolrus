use crate::{
    WiiMachine, WiiMachineApploaderCloseCallResult, WiiMachineApploaderEntryFunctionTable, WiiMachineApploaderMainCallResult,
    WiiMachineApploaderTransferRequest,
};

use super::test_support::build_standard_wii_load_report;

#[test]
fn rejects_writing_or_completing_an_apploader_main_call_result_outside_the_main_phase() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    let main_call_result = WiiMachineApploaderMainCallResult::new(true, WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00));

    let write_error = machine
        .write_apploader_main_call_result(main_call_result)
        .unwrap_err();
    let complete_error = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        write_error.message(),
        "wii machine can only write an apploader main call result during the main phase but the current phase is entry"
    );
    assert_eq!(
        complete_error.message(),
        "wii machine can only complete an apploader main call from the main phase but the current phase is entry"
    );
}

#[test]
fn rejects_writing_or_completing_an_apploader_close_call_result_outside_the_close_phase() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    let close_call_result = WiiMachineApploaderCloseCallResult::new(0x8000_3100);

    let write_error = machine
        .write_apploader_close_call_result(close_call_result)
        .unwrap_err();
    let complete_error = machine.complete_apploader_close_call().unwrap_err();

    assert_eq!(
        write_error.message(),
        "wii machine can only write an apploader close call result during the close phase but the current phase is entry"
    );
    assert_eq!(
        complete_error.message(),
        "wii machine can only complete an apploader close call from the close phase but the current phase is entry"
    );
}

#[test]
fn rejects_capturing_an_executed_apploader_return_value_outside_the_main_or_close_phase() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    let execution_state = machine.read_broadway_boot_execution_state().unwrap();

    let capture_error = machine
        .capture_apploader_call_return_value_from_execution_state(&execution_state)
        .unwrap_err();

    assert_eq!(
        capture_error.message(),
        "wii machine can only capture an executed apploader return value during the main or close phase but the current phase is entry"
    );
}

#[test]
fn rejects_advancing_apploader_main_toward_close_before_the_entry_callback_populates_the_close_address() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .write_apploader_entry_function_table(WiiMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0060, 0))
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine.begin_apploader_main_call().unwrap();
    machine
        .write_apploader_main_call_result(WiiMachineApploaderMainCallResult::new(
            false,
            WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00),
        ))
        .unwrap();

    let close_error = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        close_error.message(),
        "wii machine cannot advance from the apploader main loop toward close before the entry callback populates the close function address"
    );
}

#[test]
fn rejects_apploader_transfer_requests_that_extend_past_the_partition_image() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    machine
        .write_apploader_transfer_request(WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x20, 0xFFFC))
        .unwrap();

    let transfer_error = machine
        .satisfy_apploader_transfer_request_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        transfer_error.message(),
        "wii partition data image byte range 262128..262160 exceeds the logical partition data size 262144"
    );
}
