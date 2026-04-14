use aes::cipher::{BlockEncrypt, KeyInit};
use common_filesystem::VirtualPath;
use emulation_common_disc::{DISC_HEADER_REQUIRED_BYTE_COUNT, DiscFormat};
use emulation_wii_loader::{WiiApploaderEntryFunctionTable, WiiPartitionDecryptionKeys, WiiProgramLoadReport, WiiProgramLoadRequest, WiiProgramLoader};

use crate::{WiiMachine, WiiMachineApploaderBootstrapState, WiiMachineApploaderTransferRequest};

const COMMON_KEY_BYTES: [u8; 16] = [0x42; 16];
const TITLE_KEY_BYTES: [u8; 16] = [0x24; 16];
const TITLE_ID: u64 = 0x0001_0000_524D_4745;
const STANDARD_SYNTHETIC_MAIN_DOL_ENTRY_POINT_ADDRESS: u32 = 0x8000_3100;
pub(super) const STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT: u64 = 0x100;

pub(super) fn build_standard_wii_load_report() -> WiiProgramLoadReport {
    build_wii_load_report_with_apploader_close_return_value(STANDARD_SYNTHETIC_MAIN_DOL_ENTRY_POINT_ADDRESS)
}

pub(super) fn build_wii_load_report_with_apploader_close_return_value(apploader_close_return_value: u32) -> WiiProgramLoadReport {
    build_wii_load_report_with_apploader_bootstrap_state_and_close_return_value(
        standard_entry_populated_apploader_bootstrap_state(),
        apploader_close_return_value,
    )
}

pub(super) fn build_wii_load_report_with_apploader_bootstrap_state(apploader_bootstrap_state: WiiMachineApploaderBootstrapState) -> WiiProgramLoadReport {
    build_wii_load_report_with_apploader_bootstrap_state_and_close_return_value(apploader_bootstrap_state, STANDARD_SYNTHETIC_MAIN_DOL_ENTRY_POINT_ADDRESS)
}

fn build_wii_load_report_with_apploader_bootstrap_state_and_close_return_value(
    apploader_bootstrap_state: WiiMachineApploaderBootstrapState,
    apploader_close_return_value: u32,
) -> WiiProgramLoadReport {
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(
            EncryptedPartitionBootMetadataFixture::new(COMMON_KEY_BYTES, TITLE_KEY_BYTES, TITLE_ID, 1)
                .with_apploader_function_table(apploader_bootstrap_state.entry_function_table())
                .with_apploader_close_return_value(apploader_close_return_value),
        ),
    );

    WiiProgramLoader::build_load_report(
        WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, COMMON_KEY_BYTES)),
    )
    .unwrap()
}

pub(super) fn build_undecrypted_wii_load_report() -> WiiProgramLoadReport {
    let disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x50000, 0)], None);

    WiiProgramLoader::build_load_report(WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())).unwrap()
}

pub(super) const fn standard_entry_populated_apploader_bootstrap_state() -> WiiMachineApploaderBootstrapState {
    WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0, 0, 0)
}

pub(super) const fn standard_seeded_apploader_bootstrap_state() -> WiiMachineApploaderBootstrapState {
    WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0x8000_3100, 0x240, 0x1C00)
}

pub(super) const fn standard_main_loop_apploader_bootstrap_state() -> WiiMachineApploaderBootstrapState {
    WiiMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0x8000_3100, 0x30, 0x0C00)
}

pub(super) fn seed_apploader_bootstrap_state(
    machine: &mut WiiMachine,
    apploader_bootstrap_state: WiiMachineApploaderBootstrapState,
) {
    let function_table = apploader_bootstrap_state.entry_function_table();
    let transfer_request = apploader_bootstrap_state.transfer_request();
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();
    machine
        .write_main_ram_u32(
            apploader_bootstrap_surface.init_function_pointer_address(),
            function_table.init_function_address(),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            apploader_bootstrap_surface.main_function_pointer_address(),
            function_table.main_function_address(),
        )
        .unwrap();
    machine
        .write_main_ram_u32(
            apploader_bootstrap_surface.close_function_pointer_address(),
            function_table.close_function_address(),
        )
        .unwrap();
    machine
        .write_main_ram_u32(apploader_bootstrap_surface.transfer_target_pointer_address(), transfer_request.target_address())
        .unwrap();
    machine
        .write_main_ram_u32(apploader_bootstrap_surface.transfer_length_pointer_address(), transfer_request.byte_count())
        .unwrap();
    machine
        .write_main_ram_u32(
            apploader_bootstrap_surface.transfer_disc_offset_pointer_address(),
            transfer_request.disc_offset_word_units(),
        )
        .unwrap();
}

pub(super) fn seed_apploader_transfer_request(
    machine: &mut WiiMachine,
    transfer_request: WiiMachineApploaderTransferRequest,
) {
    let apploader_bootstrap_surface = machine.apploader_bootstrap_surface();
    machine
        .write_main_ram_u32(apploader_bootstrap_surface.transfer_target_pointer_address(), transfer_request.target_address())
        .unwrap();
    machine
        .write_main_ram_u32(apploader_bootstrap_surface.transfer_length_pointer_address(), transfer_request.byte_count())
        .unwrap();
    machine
        .write_main_ram_u32(
            apploader_bootstrap_surface.transfer_disc_offset_pointer_address(),
            transfer_request.disc_offset_word_units(),
        )
        .unwrap();
}

pub(super) fn transition_machine_to_boot_dol(
    machine: &mut WiiMachine,
    load_report: &WiiProgramLoadReport,
) -> u32 {
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_init_call().unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine.begin_apploader_main_call().unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine
        .complete_apploader_main_call_from_load_report(load_report)
        .unwrap();

    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
    machine
        .complete_apploader_main_call_from_load_report(load_report)
        .unwrap();
    machine
        .execute_current_apploader_callback_from_main_ram_until_return(STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();

    machine.complete_apploader_close_call().unwrap()
}

pub(super) fn transition_machine_to_main_dol_ready(
    machine: &mut WiiMachine,
    load_report: &WiiProgramLoadReport,
) {
    machine
        .boot_main_dol_from_load_report(load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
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
    write_big_endian_u64(disc_bytes, partition_offset + 0x1DC, TITLE_ID);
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
    apploader_function_table: WiiApploaderEntryFunctionTable,
    encrypted_title_key_bytes: [u8; 16],
    title_id: u64,
    common_key_index: u8,
    cluster_user_data_iv_bytes: [u8; 16],
    apploader_close_return_value: u32,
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
            apploader_function_table: standard_entry_populated_apploader_bootstrap_state().entry_function_table(),
            encrypted_title_key_bytes,
            title_id,
            common_key_index,
            cluster_user_data_iv_bytes,
            apploader_close_return_value: STANDARD_SYNTHETIC_MAIN_DOL_ENTRY_POINT_ADDRESS,
            title_key_bytes,
        }
    }

    fn with_apploader_function_table(
        mut self,
        apploader_function_table: WiiApploaderEntryFunctionTable,
    ) -> Self {
        self.apploader_function_table = apploader_function_table;
        self
    }

    fn with_apploader_close_return_value(
        mut self,
        apploader_close_return_value: u32,
    ) -> Self {
        self.apploader_close_return_value = apploader_close_return_value;
        self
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
        write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x2450, 0x8120_0000);
        write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x2454, 0x1800);
        write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x2458, 0x80);
        write_synthetic_apploader_body_bytes(
            &mut logical_partition_user_data_bytes,
            0x2460,
            0x1800,
            0x80,
            self.apploader_function_table,
            self.apploader_close_return_value,
        );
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

fn write_instruction_word(
    destination_bytes: &mut [u8],
    offset: usize,
    instruction_word: u32,
) {
    write_big_endian_u32(destination_bytes, offset, instruction_word);
}

fn write_main_dol_bytes(
    partition_user_data_bytes: &mut [u8],
    main_dol_offset: usize,
) {
    let main_dol_bytes = build_sample_main_dol_bytes();
    partition_user_data_bytes[main_dol_offset..main_dol_offset + main_dol_bytes.len()].copy_from_slice(&main_dol_bytes);
}

fn write_synthetic_apploader_body_bytes(
    partition_user_data_bytes: &mut [u8],
    apploader_code_offset: usize,
    apploader_code_size_bytes: usize,
    apploader_trailer_size_bytes: usize,
    apploader_function_table: WiiApploaderEntryFunctionTable,
    close_return_value: u32,
) {
    for apploader_code_byte_index in 0..apploader_code_size_bytes {
        partition_user_data_bytes[apploader_code_offset + apploader_code_byte_index] = (apploader_code_byte_index % u8::MAX as usize) as u8;
    }

    for (instruction_offset, instruction_word) in [
        (0x00usize, 0x3CE0_0000u32 | ((apploader_function_table.init_function_address() >> 16) & 0xFFFF)),
        (0x04, 0x60E7_0000 | (apploader_function_table.init_function_address() & 0xFFFF)),
        (0x08, 0x3D00_0000 | ((apploader_function_table.main_function_address() >> 16) & 0xFFFF)),
        (0x0C, 0x6108_0000 | (apploader_function_table.main_function_address() & 0xFFFF)),
        (0x10, 0x3D20_0000 | ((apploader_function_table.close_function_address() >> 16) & 0xFFFF)),
        (0x14, 0x6129_0000 | (apploader_function_table.close_function_address() & 0xFFFF)),
        (0x18, 0x90E3_0000),
        (0x1C, 0x9104_0000),
        (0x20, 0x9125_0000),
        (0x24, 0x4E80_0020),
        (0x40, 0x4E80_0020),
        (0x60, 0x3CC0_8000),
        (0x64, 0x60C6_3100),
        (0x68, 0x90C3_0000),
        (0x6C, 0x38E0_0030),
        (0x70, 0x90E4_0000),
        (0x74, 0x3900_0C00),
        (0x78, 0x9105_0000),
        (0x7C, 0x3D20_8000),
        (0x80, 0x6129_4004),
        (0x84, 0x3D40_8120),
        (0x88, 0x614A_0098),
        (0x8C, 0x9149_0000),
        (0x90, 0x3860_0001),
        (0x94, 0x4E80_0020),
        (0x98, 0x3860_0000),
        (0x9C, 0x4E80_0020),
        (0xA0, 0x3C60_0000 | ((close_return_value >> 16) & 0xFFFF)),
        (0xA4, 0x6063_0000 | (close_return_value & 0xFFFF)),
        (0xA8, 0x4E80_0020),
    ]
    .into_iter()
    {
        write_big_endian_u32(partition_user_data_bytes, apploader_code_offset + instruction_offset, instruction_word);
    }

    let apploader_trailer_offset = apploader_code_offset + apploader_code_size_bytes;
    for apploader_trailer_byte_index in 0..apploader_trailer_size_bytes {
        partition_user_data_bytes[apploader_trailer_offset + apploader_trailer_byte_index] = 0xC0 | ((apploader_trailer_byte_index % 0x20) as u8);
    }
}

fn build_sample_main_dol_bytes() -> Vec<u8> {
    let mut dol_bytes = vec![0; 0x14E];
    write_big_endian_u32(&mut dol_bytes, 0x00, 0x100);
    write_big_endian_u32(&mut dol_bytes, 0x1C, 0x148);
    write_big_endian_u32(&mut dol_bytes, 0x48, 0x8000_3100);
    write_big_endian_u32(&mut dol_bytes, 0x64, 0x8000_3200);
    write_big_endian_u32(&mut dol_bytes, 0x90, 0x48);
    write_big_endian_u32(&mut dol_bytes, 0xAC, 6);
    write_big_endian_u32(&mut dol_bytes, 0xD8, 0x8000_3300);
    write_big_endian_u32(&mut dol_bytes, 0xDC, 0x20);
    write_big_endian_u32(&mut dol_bytes, 0xE0, 0x8000_3100);
    dol_bytes[0x100..0x148].copy_from_slice(&sample_main_dol_text_section_bytes());
    dol_bytes[0x148..0x14E].copy_from_slice(&[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
    dol_bytes
}

fn sample_main_dol_text_section_bytes() -> [u8; 0x48] {
    let mut text_section_bytes = [0; 0x48];
    write_instruction_word(&mut text_section_bytes, 0x00, 0x7D88_02A6);
    write_instruction_word(&mut text_section_bytes, 0x04, 0x3C20_816F);
    write_instruction_word(&mut text_section_bytes, 0x08, 0x6021_FFF0);
    write_instruction_word(&mut text_section_bytes, 0x0C, 0x3861_0010);
    write_instruction_word(&mut text_section_bytes, 0x10, 0x6464_0001);
    write_instruction_word(&mut text_section_bytes, 0x14, 0x6084_2345);
    write_instruction_word(&mut text_section_bytes, 0x18, 0x3CC0_8000);
    write_instruction_word(&mut text_section_bytes, 0x1C, 0x60C6_31FC);
    write_instruction_word(&mut text_section_bytes, 0x20, 0x9486_0004);
    write_instruction_word(&mut text_section_bytes, 0x24, 0x3906_FFFC);
    write_instruction_word(&mut text_section_bytes, 0x28, 0x84E8_0004);
    write_instruction_word(&mut text_section_bytes, 0x2C, 0x7CCB_3378);
    write_instruction_word(&mut text_section_bytes, 0x30, 0x8D2B_0004);
    write_instruction_word(&mut text_section_bytes, 0x34, 0x9D2B_0001);
    write_instruction_word(&mut text_section_bytes, 0x38, 0xA546_0004);
    write_instruction_word(&mut text_section_bytes, 0x3C, 0xB543_0002);
    write_instruction_word(&mut text_section_bytes, 0x40, 0x7D88_03A6);
    write_instruction_word(&mut text_section_bytes, 0x44, 0x4E80_0020);
    text_section_bytes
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
