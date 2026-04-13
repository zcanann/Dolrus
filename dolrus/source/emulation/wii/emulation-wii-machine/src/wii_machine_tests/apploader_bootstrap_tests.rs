use crate::{
    WiiMachine, WiiMachineApploaderEntryFunctionTable, WiiMachineApploaderPhase, WiiMachineBootstrapDiscPartitionHandoff,
    WiiMachineBootstrapFileSystemTableLayout, WiiMachineBootstrapSystemConfiguration,
};

use super::test_support::{
    build_standard_wii_load_report, build_undecrypted_wii_load_report, seed_apploader_entry_function_table, seed_apploader_transfer_request,
    standard_apploader_function_table, standard_apploader_transfer_request,
};

#[test]
fn stages_the_apploader_bootstrap_image_and_seeds_broadway_entry_state() {
    let load_report = build_standard_wii_load_report();
    let disc_id_bytes = load_report.disc_load_report().disc_header().disc_id_bytes();
    let fst_image = load_report.fst_image().unwrap();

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
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8120_0000);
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
        crate::WiiMachineApploaderTransferRequest::new(0, 0, 0)
    );
    assert_eq!(
        machine
            .read_main_ram_bytes(0x8000_0000, disc_id_bytes.len())
            .unwrap(),
        disc_id_bytes
    );
    assert_eq!(
        machine
            .read_main_ram_bytes(0x817F_F700, fst_image.byte_count())
            .unwrap(),
        fst_image.bytes()
    );
    assert_eq!(
        machine.read_bootstrap_file_system_table_layout().unwrap(),
        Some(WiiMachineBootstrapFileSystemTableLayout::new(0x817F_F700, 0x900))
    );
    assert_eq!(
        machine.read_bootstrap_disc_partition_handoff().unwrap(),
        WiiMachineBootstrapDiscPartitionHandoff::new(*b"RMGE01", *b"RMGE", 0x8000_0000, 0, 0x0001_4000)
    );
    let system_configuration = machine.read_bootstrap_system_configuration().unwrap();
    assert_eq!(
        system_configuration,
        WiiMachineBootstrapSystemConfiguration::from_low_memory_values(
            0x0D15_EA5E,
            1,
            0x0180_0000,
            0x23,
            0,
            1,
            0x8008_F7B8,
            0x0180_0000,
            0x8179_B500,
            0x0E7B_E2C0,
            0x2B73_A840,
            0,
            0,
            0xFFFF_FFFF,
            0,
            0,
            0,
            0x8201,
            0x80,
            0x0113,
        )
        .unwrap()
    );
    for (main_ram_address, expected_word_value) in [
        (0x8000_0020, 0x0D15_EA5E),
        (0x8000_0024, 1),
        (0x8000_0028, 0x0180_0000),
        (0x8000_002C, 0x23),
        (0x8000_0030, 0),
        (0x8000_0034, 0x817F_F700),
        (0x8000_0038, 0x817F_F700),
        (0x8000_003C, 0x0000_0900),
        (0x8000_00CC, 1),
        (0x8000_00E4, 0x8008_F7B8),
        (0x8000_00F0, 0x0180_0000),
        (0x8000_00F4, 0x8179_B500),
        (0x8000_00F8, 0x0E7B_E2C0),
        (0x8000_00FC, 0x2B73_A840),
        (0x8000_30C0, 0),
        (0x8000_30C4, 0),
        (0x8000_30D8, 0xFFFF_FFFF),
        (0x8000_30DC, 0),
        (0x8000_30F0, 0),
        (0x8000_3184, 0x8000_0000),
        (0x8000_3194, 0),
        (0x8000_3198, 0x0001_4000),
    ] {
        assert_eq!(machine.read_main_ram_u32(main_ram_address).unwrap(), expected_word_value);
    }
    assert_eq!(machine.read_main_ram_bytes(0x8000_3180, 4).unwrap(), &disc_id_bytes[..4]);
    assert_eq!(machine.read_main_ram_u16(0x8000_30E0).unwrap(), 0);
    assert_eq!(machine.read_main_ram_u16(0x8000_30E6).unwrap(), 0x8201);
    assert_eq!(machine.read_main_ram_u8(0x8000_315C).unwrap(), 0x80);
    assert_eq!(machine.read_main_ram_u16(0x8000_315E).unwrap(), 0x0113);
}

#[test]
fn begins_the_apploader_init_call_from_the_entry_populated_callback_table() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    seed_apploader_entry_function_table(&mut machine, standard_apploader_function_table());

    machine.begin_apploader_init_call().unwrap();

    assert_eq!(machine.broadway_boot_state().apploader_phase(), WiiMachineApploaderPhase::Init);
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8120_0040);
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
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    seed_apploader_entry_function_table(&mut machine, standard_apploader_function_table());
    machine.begin_apploader_init_call().unwrap();

    machine.begin_apploader_main_call().unwrap();

    assert_eq!(machine.broadway_boot_state().apploader_phase(), WiiMachineApploaderPhase::Main);
    assert_eq!(machine.broadway_boot_state().program_counter(), 0x8120_0060);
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
    let read_error = machine
        .broadway_boot_state()
        .try_call_return_value()
        .unwrap_err();

    assert_eq!(
        read_error.message(),
        "wii machine broadway boot state does not have a completed call return value available yet"
    );
}

#[test]
fn rejects_apploader_init_call_before_the_entry_callback_populates_the_function_table() {
    let load_report = build_standard_wii_load_report();
    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();

    let phase_error = machine.begin_apploader_init_call().unwrap_err();

    assert_eq!(
        phase_error.message(),
        "wii machine cannot begin the apploader init call before the entry callback populates the init function address"
    );
}

#[test]
fn writes_apploader_entry_callbacks_and_transfer_requests_into_the_fixed_bootstrap_surfaces() {
    let load_report = build_standard_wii_load_report();

    let mut machine = WiiMachine::from_program_load_report(&load_report).unwrap();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();
    let function_table = standard_apploader_function_table();
    let transfer_request = standard_apploader_transfer_request();

    seed_apploader_entry_function_table(&mut machine, function_table);
    seed_apploader_transfer_request(&mut machine, transfer_request);

    assert_eq!(machine.read_apploader_entry_function_table().unwrap(), function_table);
    assert_eq!(machine.read_apploader_transfer_request().unwrap(), transfer_request);
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.init_function_pointer_address())
            .unwrap(),
        0x8120_0040
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.main_function_pointer_address())
            .unwrap(),
        0x8120_0060
    );
    assert_eq!(
        machine
            .read_main_ram_u32(apploader_bootstrap_surface.close_function_pointer_address())
            .unwrap(),
        0x8120_00A0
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
fn rejects_load_reports_without_decrypted_apploader_bootstrap_bytes() {
    let load_report = build_undecrypted_wii_load_report();

    let build_error = WiiMachine::from_program_load_report(&load_report).unwrap_err();

    assert_eq!(
        build_error.message(),
        "wii machine requires an apploader bootstrap image in the load report before bootstrap can begin"
    );
}
