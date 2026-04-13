use crate::{
    WiiMachine, WiiMachineApploaderMainCallResult, WiiMachineApploaderMainLoopDisposition, WiiMachineApploaderPhase, WiiMachineApploaderTransferRequest,
};

use super::test_support::{build_standard_wii_load_report, seed_machine_to_main_phase, transition_machine_to_boot_dol};

#[test]
fn services_apploader_transfer_requests_from_the_decrypted_partition_image() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    let transfer_request = WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00);

    machine
        .write_apploader_transfer_request(transfer_request)
        .unwrap();
    machine
        .satisfy_apploader_transfer_request_from_load_report(&load_report)
        .unwrap();

    assert_eq!(
        machine.read_main_ram_bytes(0x8000_3100, 0x30).unwrap(),
        &load_report
            .data_partition_image()
            .unwrap()
            .read_bytes(0x3000, 0x30)
            .unwrap()[..]
    );
}

#[test]
fn completes_a_continuing_apploader_main_call_by_copying_bytes_and_restaging_main() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    seed_machine_to_main_phase(&mut machine);
    machine
        .write_apploader_main_call_result(WiiMachineApploaderMainCallResult::new(
            true,
            WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00),
        ))
        .unwrap();

    let loop_disposition = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();

    assert_eq!(loop_disposition, WiiMachineApploaderMainLoopDisposition::Continue);
    assert_eq!(machine.broadway_boot_state().apploader_phase(), WiiMachineApploaderPhase::Main);
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8120_0060);
    assert_eq!(
        machine.read_main_ram_bytes(0x8000_3100, 0x30).unwrap(),
        &load_report
            .data_partition_image()
            .unwrap()
            .read_bytes(0x3000, 0x30)
            .unwrap()[..]
    );
    assert_eq!(
        machine
            .broadway_boot_state()
            .general_purpose_register(3)
            .unwrap(),
        0x8130_0004
    );
    assert_eq!(
        machine
            .broadway_boot_state()
            .general_purpose_register(4)
            .unwrap(),
        0x8130_0008
    );
    assert_eq!(
        machine
            .broadway_boot_state()
            .general_purpose_register(5)
            .unwrap(),
        0x8130_000C
    );
}

#[test]
fn completes_a_finished_apploader_main_call_by_advancing_toward_close() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    seed_machine_to_main_phase(&mut machine);
    machine
        .write_apploader_main_call_result(WiiMachineApploaderMainCallResult::new(
            false,
            WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00),
        ))
        .unwrap();

    let loop_disposition = machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();

    assert_eq!(loop_disposition, WiiMachineApploaderMainLoopDisposition::AdvanceToClose);
    assert_eq!(machine.broadway_boot_state().apploader_phase(), WiiMachineApploaderPhase::Close);
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8120_0080);
    assert_eq!(machine.read_main_ram_bytes(0x8000_3100, 0x30).unwrap(), &[0; 0x30]);
}

#[test]
fn completes_an_apploader_close_call_by_staging_the_returned_main_dol_entry_point() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let close_call_result = transition_machine_to_boot_dol(&mut machine, &load_report, 0x8000_3100);

    assert_eq!(close_call_result, crate::WiiMachineApploaderCloseCallResult::new(0x8000_3100));
    assert_eq!(machine.broadway_boot_state().apploader_phase(), WiiMachineApploaderPhase::BootDol);
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8000_3100);
    assert_eq!(machine.broadway_boot_state().link_register(), 0);
    assert_eq!(
        machine
            .broadway_boot_state()
            .general_purpose_register(3)
            .unwrap(),
        0x8000_3100
    );
    let read_error = machine.read_apploader_close_call_result().unwrap_err();

    assert_eq!(
        read_error.message(),
        "wii machine broadway boot state does not have a completed call return value available yet"
    );
}
