use aes::cipher::{BlockEncrypt, KeyInit};
use common_filesystem::VirtualPath;
use emulation_common_disc::{DISC_HEADER_REQUIRED_BYTE_COUNT, DiscFormat};
use emulation_wii_loader::{WiiPartitionDecryptionKeys, WiiProgramLoadRequest, WiiProgramLoader};

use crate::{
    WiiMachine, WiiMachineApploaderCloseCallResult, WiiMachineApploaderEntryFunctionTable, WiiMachineApploaderMainCallResult,
    WiiMachineApploaderMainLoopDisposition, WiiMachineApploaderPhase, WiiMachineApploaderTransferRequest,
};

#[test]
fn stages_the_apploader_bootstrap_image_and_seeds_broadway_entry_state() {
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();

    let machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_image = load_report.apploader_bootstrap_image().unwrap();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();

    assert_eq!(
        machine
            .read_main_ram_bytes(apploader_bootstrap_image.load_address(), apploader_bootstrap_image.byte_count())
            .unwrap(),
        apploader_bootstrap_image.bytes()
    );
    assert_eq!(
        machine.broadway_boot_state().machine_state_register(),
        load_report.cpu_model().default_machine_state_register
    );
    assert_eq!(machine.broadway_boot_state().apploader_phase(), WiiMachineApploaderPhase::Entry);
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8123_4560);
    assert_eq!(machine.broadway_boot_state().link_register(), 0);
    assert_eq!(
        machine
            .broadway_boot_state()
            .general_purpose_register(1)
            .unwrap(),
        0x816F_FFF0
    );
    assert_eq!(
        machine
            .broadway_boot_state()
            .general_purpose_register(3)
            .unwrap(),
        apploader_bootstrap_surface.init_function_pointer_address()
    );
    assert_eq!(
        machine
            .broadway_boot_state()
            .general_purpose_register(4)
            .unwrap(),
        apploader_bootstrap_surface.main_function_pointer_address()
    );
    assert_eq!(
        machine
            .broadway_boot_state()
            .general_purpose_register(5)
            .unwrap(),
        apploader_bootstrap_surface.close_function_pointer_address()
    );
    assert_eq!(
        machine.read_apploader_entry_function_table().unwrap(),
        WiiMachineApploaderEntryFunctionTable::new(0, 0, 0)
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.report_stub_address())
            .unwrap(),
        0x4E80_0020
    );
    assert_eq!(
        machine.read_apploader_transfer_request().unwrap(),
        WiiMachineApploaderTransferRequest::new(0, 0, 0)
    );
}

#[test]
fn begins_the_apploader_init_call_from_the_entry_populated_callback_table() {
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .write_apploader_entry_function_table(WiiMachineApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000))
        .unwrap();

    machine.begin_apploader_init_call().unwrap();

    assert_eq!(machine.broadway_boot_state().apploader_phase(), WiiMachineApploaderPhase::Init);
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8123_1000);
    assert_eq!(machine.broadway_boot_state().link_register(), 0);
    assert_eq!(
        machine
            .broadway_boot_state()
            .general_purpose_register(3)
            .unwrap(),
        0x8130_0000
    );
    assert_eq!(
        machine
            .broadway_boot_state()
            .general_purpose_register(4)
            .unwrap(),
        0x8000_4004
    );
    assert_eq!(
        machine
            .broadway_boot_state()
            .general_purpose_register(5)
            .unwrap(),
        0x8000_4008
    );
}

#[test]
fn begins_the_apploader_main_call_after_init() {
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .write_apploader_entry_function_table(WiiMachineApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000))
        .unwrap();
    machine.begin_apploader_init_call().unwrap();

    machine.begin_apploader_main_call().unwrap();

    assert_eq!(machine.broadway_boot_state().apploader_phase(), WiiMachineApploaderPhase::Main);
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8123_2000);
    assert_eq!(machine.broadway_boot_state().link_register(), 0);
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
    let read_error = machine.read_apploader_main_call_result().unwrap_err();

    assert_eq!(
        read_error.message(),
        "wii machine broadway boot state does not have a completed call return value available yet"
    );
}

#[test]
fn rejects_apploader_init_call_before_the_entry_callback_populates_the_function_table() {
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let phase_error = machine.begin_apploader_init_call().unwrap_err();

    assert_eq!(
        phase_error.message(),
        "wii machine cannot begin the apploader init call before the entry callback populates the init function address"
    );
}

#[test]
fn writes_apploader_entry_callbacks_and_transfer_requests_into_the_fixed_bootstrap_surfaces() {
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();

    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();
    let function_table = WiiMachineApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000);
    let transfer_request = WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x240, 0x1C00);

    machine
        .write_apploader_entry_function_table(function_table)
        .unwrap();
    machine
        .write_apploader_transfer_request(transfer_request)
        .unwrap();

    assert_eq!(machine.read_apploader_entry_function_table().unwrap(), function_table);
    assert_eq!(machine.read_apploader_transfer_request().unwrap(), transfer_request);
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.init_function_pointer_address())
            .unwrap(),
        0x8123_1000
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.main_function_pointer_address())
            .unwrap(),
        0x8123_2000
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.close_function_pointer_address())
            .unwrap(),
        0x8123_3000
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.transfer_target_pointer_address())
            .unwrap(),
        0x8000_3100
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.transfer_length_pointer_address())
            .unwrap(),
        0x240
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.transfer_disc_offset_pointer_address())
            .unwrap(),
        0x1C00
    );
}

#[test]
fn services_apploader_transfer_requests_from_the_decrypted_partition_image() {
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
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
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .write_apploader_entry_function_table(WiiMachineApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000))
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine.begin_apploader_main_call().unwrap();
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
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8123_2000);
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
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .write_apploader_entry_function_table(WiiMachineApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000))
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine.begin_apploader_main_call().unwrap();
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
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8123_3000);
    assert_eq!(machine.read_main_ram_bytes(0x8000_3100, 0x30).unwrap(), &[0; 0x30]);
}

#[test]
fn completes_an_apploader_close_call_by_staging_the_returned_main_dol_entry_point() {
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .write_apploader_entry_function_table(WiiMachineApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000))
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine.begin_apploader_main_call().unwrap();
    machine
        .write_apploader_main_call_result(WiiMachineApploaderMainCallResult::new(
            false,
            WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00),
        ))
        .unwrap();
    machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();
    machine
        .write_apploader_close_call_result(WiiMachineApploaderCloseCallResult::new(0x8000_3100))
        .unwrap();

    let close_call_result = machine.complete_apploader_close_call().unwrap();

    assert_eq!(close_call_result, WiiMachineApploaderCloseCallResult::new(0x8000_3100));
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

#[test]
fn stages_the_typed_main_dol_into_mem1_after_the_close_callback_returns() {
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .write_apploader_entry_function_table(WiiMachineApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000))
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine.begin_apploader_main_call().unwrap();
    machine
        .write_apploader_main_call_result(WiiMachineApploaderMainCallResult::new(
            false,
            WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00),
        ))
        .unwrap();
    machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();
    machine
        .write_apploader_close_call_result(WiiMachineApploaderCloseCallResult::new(0x8000_3100))
        .unwrap();
    machine.complete_apploader_close_call().unwrap();

    machine.stage_main_dol_from_load_report(&load_report).unwrap();

    assert_eq!(machine.broadway_boot_state().apploader_phase(), WiiMachineApploaderPhase::MainDolReady);
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8000_3100);
    assert_eq!(machine.read_main_ram_bytes(0x8000_3100, 4).unwrap(), &[0x10, 0x11, 0x12, 0x13]);
    assert_eq!(machine.read_main_ram_bytes(0x8000_3200, 6).unwrap(), &[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
    assert_eq!(machine.read_main_ram_bytes(0x8000_3300, 0x20).unwrap(), &[0; 0x20]);
}

#[test]
fn rejects_staging_a_main_dol_when_the_close_callback_entry_point_disagrees_with_the_typed_image() {
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .write_apploader_entry_function_table(WiiMachineApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000))
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine.begin_apploader_main_call().unwrap();
    machine
        .write_apploader_main_call_result(WiiMachineApploaderMainCallResult::new(
            false,
            WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00),
        ))
        .unwrap();
    machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();
    machine
        .write_apploader_close_call_result(WiiMachineApploaderCloseCallResult::new(0x8000_3400))
        .unwrap();
    machine.complete_apploader_close_call().unwrap();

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
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .write_apploader_entry_function_table(WiiMachineApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0x8123_3000))
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine.begin_apploader_main_call().unwrap();
    machine
        .write_apploader_main_call_result(WiiMachineApploaderMainCallResult::new(
            false,
            WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x30, 0x0C00),
        ))
        .unwrap();
    machine
        .complete_apploader_main_call_from_load_report(&load_report)
        .unwrap();
    machine
        .write_apploader_close_call_result(WiiMachineApploaderCloseCallResult::new(0x8000_3100))
        .unwrap();
    machine.complete_apploader_close_call().unwrap();
    machine.stage_main_dol_from_load_report(&load_report).unwrap();

    let stage_error = machine
        .stage_main_dol_from_load_report(&load_report)
        .unwrap_err();

    assert_eq!(
        stage_error.message(),
        "wii machine can only stage the main DOL during the boot-dol phase but the current phase is main-dol-ready"
    );
}

#[test]
fn rejects_writing_or_completing_an_apploader_main_call_result_outside_the_main_phase() {
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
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
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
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
fn rejects_advancing_apploader_main_toward_close_before_the_entry_callback_populates_the_close_address() {
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    machine
        .write_apploader_entry_function_table(WiiMachineApploaderEntryFunctionTable::new(0x8123_1000, 0x8123_2000, 0))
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
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let title_id = 0x0001_0000_524D_4745;
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
    );
    let load_report = WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
    )
    .unwrap();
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

#[test]
fn rejects_load_reports_without_decrypted_apploader_bootstrap_bytes() {
    let disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x50000, 0)], None);
    let load_report = WiiProgramLoader::build_load_report(WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())).unwrap();

    let build_error = WiiMachine::from_program_load_report(&load_report).unwrap_err();

    assert_eq!(
        build_error.message(),
        "wii machine requires an apploader bootstrap image in the load report before bootstrap can begin"
    );
}

fn build_disc_header_bytes(
    format: DiscFormat,
    disc_id_bytes: [u8; 6],
    game_title_text: &str,
) -> [u8; DISC_HEADER_REQUIRED_BYTE_COUNT] {
    let mut disc_header_bytes = [0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
    disc_header_bytes[..disc_id_bytes.len()].copy_from_slice(&disc_id_bytes);
    disc_header_bytes[0x06] = 1;
    disc_header_bytes[0x07] = 2;
    disc_header_bytes[0x08] = 1;
    disc_header_bytes[0x09] = 4;
    match format {
        DiscFormat::GameCubeOpticalDisc => {
            disc_header_bytes[0x1C..0x20].copy_from_slice(&0xC233_9F3Du32.to_be_bytes());
        }
        DiscFormat::WiiOpticalDisc => {
            disc_header_bytes[0x18..0x1C].copy_from_slice(&0x5D1C_9EA3u32.to_be_bytes());
        }
    }

    let game_title_bytes = game_title_text.as_bytes();
    disc_header_bytes[0x20..0x20 + game_title_bytes.len()].copy_from_slice(game_title_bytes);
    disc_header_bytes
}

fn build_wii_disc_bytes(
    disc_id_bytes: [u8; 6],
    game_title_text: &str,
    partition_entries: &[(u32, u32)],
    encrypted_partition_boot_metadata_fixture: Option<EncryptedPartitionBootMetadataFixture>,
) -> Vec<u8> {
    let partition_table_offset = 0x40020usize;
    let maximum_partition_offset = partition_entries
        .iter()
        .map(|(partition_offset_bytes, _)| *partition_offset_bytes as usize)
        .max()
        .unwrap_or(0);
    let encrypted_partition_cluster_required_byte_count = if let Some(encrypted_partition_boot_metadata_fixture) = encrypted_partition_boot_metadata_fixture {
        maximum_partition_offset
            + 0x20000
            + encrypted_partition_boot_metadata_fixture
                .encrypted_partition_data_bytes(0x40000)
                .len()
    } else {
        maximum_partition_offset + 0x20001
    };
    let disc_byte_count = encrypted_partition_cluster_required_byte_count.max(partition_table_offset + (partition_entries.len() * 8));
    let mut disc_bytes = vec![0u8; disc_byte_count];

    disc_bytes[..DISC_HEADER_REQUIRED_BYTE_COUNT].copy_from_slice(&build_disc_header_bytes(DiscFormat::WiiOpticalDisc, disc_id_bytes, game_title_text));
    write_big_endian_u32(&mut disc_bytes, 0x40000, partition_entries.len() as u32);
    write_big_endian_u32(&mut disc_bytes, 0x40004, (partition_table_offset as u32) >> 2);

    for (partition_index, (partition_offset_bytes, partition_kind_type_code)) in partition_entries.iter().enumerate() {
        let partition_table_entry_offset = partition_table_offset + (partition_index * 8);
        write_big_endian_u32(&mut disc_bytes, partition_table_entry_offset, partition_offset_bytes >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_table_entry_offset + 4, *partition_kind_type_code);
        write_partition_header_bytes(&mut disc_bytes, *partition_offset_bytes as usize);
        if let Some(encrypted_partition_boot_metadata_fixture) = encrypted_partition_boot_metadata_fixture {
            write_encrypted_partition_boot_metadata_cluster(&mut disc_bytes, *partition_offset_bytes as usize, encrypted_partition_boot_metadata_fixture);
        }
    }

    disc_bytes
}

fn write_partition_header_bytes(
    disc_bytes: &mut [u8],
    partition_offset: usize,
) {
    write_big_endian_u32(disc_bytes, partition_offset, 0x0001_0001);
    disc_bytes[partition_offset + 0x1BF..partition_offset + 0x1CF].copy_from_slice(&[
        0x10, 0x32, 0x54, 0x76, 0x98, 0xBA, 0xDC, 0xFE, 0x55, 0x44, 0x33, 0x22, 0x11, 0xAA, 0xBB, 0xCC,
    ]);
    write_big_endian_u64(disc_bytes, partition_offset + 0x1DC, 0x0001_0000_524D_4745);
    disc_bytes[partition_offset + 0x1F1] = 1;
    write_big_endian_u32(disc_bytes, partition_offset + 0x2A4, 0x100);
    write_big_endian_u32(disc_bytes, partition_offset + 0x2A8, 0x2C0 >> 2);
    write_big_endian_u32(disc_bytes, partition_offset + 0x2AC, 0x80);
    write_big_endian_u32(disc_bytes, partition_offset + 0x2B0, 0x400 >> 2);
    write_big_endian_u32(disc_bytes, partition_offset + 0x2B4, 0x1000 >> 2);
    write_big_endian_u32(disc_bytes, partition_offset + 0x2B8, 0x20000 >> 2);
    write_big_endian_u32(disc_bytes, partition_offset + 0x2BC, 0x40000 >> 2);
}

fn write_encrypted_partition_boot_metadata_cluster(
    disc_bytes: &mut [u8],
    partition_offset: usize,
    encrypted_partition_boot_metadata_fixture: EncryptedPartitionBootMetadataFixture,
) {
    disc_bytes[partition_offset + 0x1BF..partition_offset + 0x1CF].copy_from_slice(&encrypted_partition_boot_metadata_fixture.encrypted_title_key_bytes());
    write_big_endian_u64(disc_bytes, partition_offset + 0x1DC, encrypted_partition_boot_metadata_fixture.title_id());
    disc_bytes[partition_offset + 0x1F1] = encrypted_partition_boot_metadata_fixture.common_key_index();

    let data_cluster_offset = partition_offset + 0x20000;
    let encrypted_partition_data_bytes = encrypted_partition_boot_metadata_fixture.encrypted_partition_data_bytes(0x40000);
    disc_bytes[data_cluster_offset..data_cluster_offset + encrypted_partition_data_bytes.len()].copy_from_slice(&encrypted_partition_data_bytes);
}

#[derive(Clone, Copy)]
struct EncryptedPartitionBootMetadataFixture {
    encrypted_title_key_bytes: [u8; 16],
    title_id: u64,
    common_key_index: u8,
    cluster_user_data_iv_bytes: [u8; 16],
    title_key_bytes: [u8; 16],
}

impl EncryptedPartitionBootMetadataFixture {
    fn new(
        common_key_bytes: [u8; 16],
        title_key_bytes: [u8; 16],
        title_id: u64,
        common_key_index: u8,
    ) -> Self {
        let cluster_user_data_iv_bytes = [
            0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x8B, 0x8C, 0x8D, 0x8E, 0x8F,
        ];
        let encrypted_title_key_bytes = encrypt_title_key_bytes(common_key_bytes, title_id, title_key_bytes);

        Self {
            encrypted_title_key_bytes,
            title_id,
            common_key_index,
            cluster_user_data_iv_bytes,
            title_key_bytes,
        }
    }

    const fn encrypted_title_key_bytes(self) -> [u8; 16] {
        self.encrypted_title_key_bytes
    }

    const fn title_id(self) -> u64 {
        self.title_id
    }

    const fn common_key_index(self) -> u8 {
        self.common_key_index
    }

    fn encrypted_partition_data_bytes(
        self,
        partition_data_size_bytes: usize,
    ) -> Vec<u8> {
        let mut logical_partition_user_data_bytes = vec![0u8; partition_data_size_bytes];
        write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x420, 0x3000);
        write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x424, 0x4000);
        write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x428, 0x500);
        write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x42C, 0x900);
        logical_partition_user_data_bytes[0x2440..0x2450].copy_from_slice(&[
            b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
        ]);
        write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x2450, 0x8123_4560);
        write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x2454, 0x1800);
        write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x2458, 0x80);
        write_main_dol_bytes(&mut logical_partition_user_data_bytes, 0x3000);

        let cluster_user_data_byte_count = 0x7C00usize;
        let cluster_count = logical_partition_user_data_bytes
            .len()
            .div_ceil(cluster_user_data_byte_count);
        let mut encrypted_partition_data_bytes = Vec::with_capacity(cluster_count * 0x8000);

        for cluster_index in 0..cluster_count {
            let cluster_user_data_start_offset = cluster_index * cluster_user_data_byte_count;
            let cluster_user_data_end_offset = (cluster_user_data_start_offset + cluster_user_data_byte_count).min(logical_partition_user_data_bytes.len());
            let mut cluster_hash_plaintext_bytes = vec![0u8; 0x400];
            let cluster_user_data_iv_bytes = [
                self.cluster_user_data_iv_bytes[0].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[1].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[2].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[3].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[4].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[5].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[6].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[7].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[8].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[9].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[10].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[11].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[12].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[13].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[14].wrapping_add(cluster_index as u8),
                self.cluster_user_data_iv_bytes[15].wrapping_add(cluster_index as u8),
            ];
            cluster_hash_plaintext_bytes[0x3D0..0x3E0].copy_from_slice(&cluster_user_data_iv_bytes);

            let mut cluster_user_data_plaintext_bytes = vec![0u8; cluster_user_data_byte_count];
            cluster_user_data_plaintext_bytes[..cluster_user_data_end_offset - cluster_user_data_start_offset]
                .copy_from_slice(&logical_partition_user_data_bytes[cluster_user_data_start_offset..cluster_user_data_end_offset]);

            encrypted_partition_data_bytes.extend_from_slice(&aes128_cbc_encrypt_no_padding(self.title_key_bytes, [0; 16], &cluster_hash_plaintext_bytes));
            encrypted_partition_data_bytes.extend_from_slice(&aes128_cbc_encrypt_no_padding(
                self.title_key_bytes,
                cluster_user_data_iv_bytes,
                &cluster_user_data_plaintext_bytes,
            ));
        }

        encrypted_partition_data_bytes
    }
}

fn write_big_endian_u32(
    disc_bytes: &mut [u8],
    byte_offset: usize,
    value: u32,
) {
    disc_bytes[byte_offset..byte_offset + 4].copy_from_slice(&value.to_be_bytes());
}

fn write_big_endian_u64(
    disc_bytes: &mut [u8],
    byte_offset: usize,
    value: u64,
) {
    disc_bytes[byte_offset..byte_offset + 8].copy_from_slice(&value.to_be_bytes());
}

fn write_main_dol_bytes(
    partition_user_data_bytes: &mut [u8],
    main_dol_offset: usize,
) {
    let main_dol_bytes = build_sample_main_dol_bytes();
    partition_user_data_bytes[main_dol_offset..main_dol_offset + main_dol_bytes.len()].copy_from_slice(&main_dol_bytes);
}

fn build_sample_main_dol_bytes() -> Vec<u8> {
    let mut dol_bytes = vec![0; 0x126];
    write_big_endian_u32(&mut dol_bytes, 0x00, 0x100);
    write_big_endian_u32(&mut dol_bytes, 0x1C, 0x120);
    write_big_endian_u32(&mut dol_bytes, 0x48, 0x8000_3100);
    write_big_endian_u32(&mut dol_bytes, 0x64, 0x8000_3200);
    write_big_endian_u32(&mut dol_bytes, 0x90, 4);
    write_big_endian_u32(&mut dol_bytes, 0xAC, 6);
    write_big_endian_u32(&mut dol_bytes, 0xD8, 0x8000_3300);
    write_big_endian_u32(&mut dol_bytes, 0xDC, 0x20);
    write_big_endian_u32(&mut dol_bytes, 0xE0, 0x8000_3100);
    dol_bytes[0x100..0x104].copy_from_slice(&[0x10, 0x11, 0x12, 0x13]);
    dol_bytes[0x120..0x126].copy_from_slice(&[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
    dol_bytes
}

fn encrypt_title_key_bytes(
    common_key_bytes: [u8; 16],
    title_id: u64,
    title_key_bytes: [u8; 16],
) -> [u8; 16] {
    let mut title_key_initialization_vector_bytes = [0u8; 16];
    title_key_initialization_vector_bytes[..8].copy_from_slice(&title_id.to_be_bytes());
    let encrypted_title_key_bytes = aes128_cbc_encrypt_no_padding(common_key_bytes, title_key_initialization_vector_bytes, &title_key_bytes);
    let mut fixed_encrypted_title_key_bytes = [0u8; 16];
    fixed_encrypted_title_key_bytes.copy_from_slice(&encrypted_title_key_bytes);
    fixed_encrypted_title_key_bytes
}

fn aes128_cbc_encrypt_no_padding(
    key_bytes: [u8; 16],
    initialization_vector_bytes: [u8; 16],
    plaintext_bytes: &[u8],
) -> Vec<u8> {
    let cipher = aes::Aes128::new(aes::cipher::generic_array::GenericArray::from_slice(&key_bytes));
    let mut previous_ciphertext_block_bytes = initialization_vector_bytes;
    let mut encrypted_bytes = vec![0u8; plaintext_bytes.len()];

    for (block_index, plaintext_block_bytes) in plaintext_bytes.chunks_exact(16).enumerate() {
        let encrypted_block_offset = block_index * 16;
        let mut xored_block_bytes = [0u8; 16];
        for byte_index in 0..16 {
            xored_block_bytes[byte_index] = plaintext_block_bytes[byte_index] ^ previous_ciphertext_block_bytes[byte_index];
        }

        let mut encrypted_block = aes::cipher::generic_array::GenericArray::clone_from_slice(&xored_block_bytes);
        cipher.encrypt_block(&mut encrypted_block);
        encrypted_bytes[encrypted_block_offset..encrypted_block_offset + 16].copy_from_slice(&encrypted_block);
        previous_ciphertext_block_bytes.copy_from_slice(&encrypted_block);
    }

    encrypted_bytes
}
