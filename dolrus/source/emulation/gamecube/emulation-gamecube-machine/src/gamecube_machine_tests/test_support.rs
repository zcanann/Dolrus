use common_filesystem::VirtualPath;
use emulation_common_disc::{DISC_HEADER_REQUIRED_BYTE_COUNT, DiscFormat};
use emulation_gamecube_loader::{GameCubeProgramLoadReport, GameCubeProgramLoadRequest, GameCubeProgramLoader};

use crate::{GameCubeMachine, GameCubeMachineApploaderEntryFunctionTable, GameCubeMachineApploaderTransferRequest};

const STANDARD_SYNTHETIC_MAIN_DOL_ENTRY_POINT_ADDRESS: u32 = 0x8000_3100;
pub(super) const STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT: u64 = 0x100;

pub(super) fn build_standard_gamecube_load_report() -> GameCubeProgramLoadReport {
    build_gamecube_load_report_with_apploader_close_return_value(STANDARD_SYNTHETIC_MAIN_DOL_ENTRY_POINT_ADDRESS)
}

pub(super) fn build_gamecube_load_report_with_apploader_close_return_value(apploader_close_return_value: u32) -> GameCubeProgramLoadReport {
    build_gamecube_load_report_with_apploader_function_table_and_close_return_value(standard_apploader_function_table(), apploader_close_return_value)
}

pub(super) fn build_gamecube_load_report_with_apploader_function_table(
    apploader_function_table: GameCubeMachineApploaderEntryFunctionTable
) -> GameCubeProgramLoadReport {
    build_gamecube_load_report_with_apploader_function_table_and_close_return_value(apploader_function_table, STANDARD_SYNTHETIC_MAIN_DOL_ENTRY_POINT_ADDRESS)
}

pub(super) fn build_gamecube_load_report_with_ipl() -> GameCubeProgramLoadReport {
    build_gamecube_load_report(
        Some(build_sample_ipl_dump_bytes()),
        standard_apploader_function_table(),
        STANDARD_SYNTHETIC_MAIN_DOL_ENTRY_POINT_ADDRESS,
    )
}

fn build_gamecube_load_report_with_apploader_function_table_and_close_return_value(
    apploader_function_table: GameCubeMachineApploaderEntryFunctionTable,
    apploader_close_return_value: u32,
) -> GameCubeProgramLoadReport {
    build_gamecube_load_report(None, apploader_function_table, apploader_close_return_value)
}

fn build_gamecube_load_report(
    ipl_bytes: Option<Vec<u8>>,
    apploader_function_table: GameCubeMachineApploaderEntryFunctionTable,
    apploader_close_return_value: u32,
) -> GameCubeProgramLoadReport {
    let disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
    let disc_bytes = write_gamecube_boot_metadata(disc_bytes, apploader_function_table, apploader_close_return_value);
    let mut load_request = GameCubeProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes);
    if let Some(ipl_bytes) = ipl_bytes.as_ref() {
        load_request = load_request.with_ipl_bytes(VirtualPath::new("firmware/gc-ipl.bin"), ipl_bytes);
    }

    GameCubeProgramLoader::build_load_report(load_request).unwrap()
}

pub(super) fn expected_ipl_bootstrap_bytes() -> Vec<u8> {
    (0..0x100).map(|byte_index| byte_index as u8).collect()
}

pub(super) const fn standard_apploader_function_table() -> GameCubeMachineApploaderEntryFunctionTable {
    GameCubeMachineApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0060, 0x8120_00A0)
}

pub(super) const fn standard_apploader_transfer_request() -> GameCubeMachineApploaderTransferRequest {
    GameCubeMachineApploaderTransferRequest::new(0x8000_3100, 0x240, 0x0C00)
}

pub(super) const fn standard_main_loop_apploader_bootstrap_state() -> crate::GameCubeMachineApploaderBootstrapState {
    crate::GameCubeMachineApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0x8000_3100, 0x30, 0x0C00)
}

pub(super) fn seed_apploader_entry_function_table(
    machine: &mut GameCubeMachine,
    function_table: GameCubeMachineApploaderEntryFunctionTable,
) {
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
}

pub(super) fn seed_apploader_transfer_request(
    machine: &mut GameCubeMachine,
    transfer_request: GameCubeMachineApploaderTransferRequest,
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
    machine: &mut GameCubeMachine,
    load_report: &GameCubeProgramLoadReport,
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
    machine: &mut GameCubeMachine,
    load_report: &GameCubeProgramLoadReport,
) {
    machine
        .boot_main_dol_from_load_report(load_report, STANDARD_APPLOADER_CALLBACK_MAX_INSTRUCTION_COUNT)
        .unwrap();
}

fn build_disc_header_bytes(
    format: DiscFormat,
    disc_id_bytes: [u8; 6],
    game_title_text: &str,
) -> Vec<u8> {
    let mut disc_bytes = vec![0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
    disc_bytes[..disc_id_bytes.len()].copy_from_slice(&disc_id_bytes);
    disc_bytes[0x06] = 1;
    disc_bytes[0x07] = 2;
    disc_bytes[0x08] = 1;
    disc_bytes[0x09] = 4;
    match format {
        DiscFormat::GameCubeOpticalDisc => {
            disc_bytes[0x1C..0x20].copy_from_slice(&0xC233_9F3Du32.to_be_bytes());
        }
        DiscFormat::WiiOpticalDisc => {
            disc_bytes[0x18..0x1C].copy_from_slice(&0x5D1C_9EA3u32.to_be_bytes());
        }
    }

    let game_title_bytes = game_title_text.as_bytes();
    disc_bytes[0x20..0x20 + game_title_bytes.len()].copy_from_slice(game_title_bytes);
    disc_bytes
}

fn write_gamecube_boot_metadata(
    mut disc_bytes: Vec<u8>,
    apploader_function_table: GameCubeMachineApploaderEntryFunctionTable,
    apploader_close_return_value: u32,
) -> Vec<u8> {
    let main_dol_bytes = build_sample_main_dol_bytes();
    let apploader_total_byte_count = 0x18A0usize;
    let required_disc_byte_count = (0x2440 + apploader_total_byte_count)
        .max(0x4000 + 0x500)
        .max(0x3000 + main_dol_bytes.len());
    if disc_bytes.len() < required_disc_byte_count {
        disc_bytes.resize(required_disc_byte_count, 0);
    }

    disc_bytes[0x440..0x2440].copy_from_slice(&build_sample_bi2_bytes());
    write_big_endian_u32(disc_bytes.as_mut_slice(), 0x420, 0x3000);
    write_big_endian_u32(disc_bytes.as_mut_slice(), 0x424, 0x4000);
    write_big_endian_u32(disc_bytes.as_mut_slice(), 0x428, 0x500);
    write_big_endian_u32(disc_bytes.as_mut_slice(), 0x42C, 0x900);
    disc_bytes[0x2440..0x2450].copy_from_slice(&[
        b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
    ]);
    write_big_endian_u32(disc_bytes.as_mut_slice(), 0x2450, 0x8120_0000);
    write_big_endian_u32(disc_bytes.as_mut_slice(), 0x2454, 0x1800);
    write_big_endian_u32(disc_bytes.as_mut_slice(), 0x2458, 0x80);
    write_synthetic_apploader_body_bytes(
        disc_bytes.as_mut_slice(),
        0x2460,
        0x1800,
        0x80,
        apploader_function_table,
        apploader_close_return_value,
    );
    disc_bytes[0x3000..0x3000 + main_dol_bytes.len()].copy_from_slice(&main_dol_bytes);

    disc_bytes
}

fn build_sample_bi2_bytes() -> [u8; 0x2000] {
    let mut bi2_bytes = [0u8; 0x2000];
    for bi2_byte_index in 0..bi2_bytes.len() {
        bi2_bytes[bi2_byte_index] = (bi2_byte_index % u8::MAX as usize) as u8;
    }
    write_big_endian_u32(&mut bi2_bytes, 0x00, 0x20);
    write_big_endian_u32(&mut bi2_bytes, 0x04, 0x0180_0000);
    write_big_endian_u32(&mut bi2_bytes, 0x08, 0x100);
    write_big_endian_u32(&mut bi2_bytes, 0x0C, 1);
    write_big_endian_u32(&mut bi2_bytes, 0x18, 1);
    bi2_bytes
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

fn build_sample_ipl_dump_bytes() -> Vec<u8> {
    let mut raw_ipl_dump_bytes = vec![0xAA; 0x100];
    let mut encrypted_bootstrap_bytes = expected_ipl_bootstrap_bytes();
    descramble_ipl_bootstrap_bytes(&mut encrypted_bootstrap_bytes);
    raw_ipl_dump_bytes.extend_from_slice(&encrypted_bootstrap_bytes);
    raw_ipl_dump_bytes
}

fn write_big_endian_u32(
    destination_bytes: &mut [u8],
    offset: usize,
    value: u32,
) {
    destination_bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}

fn write_instruction_word(
    destination_bytes: &mut [u8],
    offset: usize,
    instruction_word: u32,
) {
    write_big_endian_u32(destination_bytes, offset, instruction_word);
}

fn descramble_ipl_bootstrap_bytes(bytes: &mut [u8]) {
    let mut accumulator = 0u8;
    let mut accumulated_bit_count = 0u8;
    let mut t_state = 0x2953u16;
    let mut u_state = 0xD9C2u16;
    let mut v_state = 0x3FF1u16;
    let mut x_state = 1u8;

    for bootstrap_byte in bytes.iter_mut() {
        for _ in 0..8 {
            let t_low_bit = (t_state & 1) as u8;
            let t_next_bit = ((t_state >> 1) & 1) as u8;
            let u_low_bit = (u_state & 1) as u8;
            let u_next_bit = ((u_state >> 1) & 1) as u8;
            let v_low_bit = (v_state & 1) as u8;

            x_state ^= t_next_bit ^ v_low_bit;
            x_state ^= u_low_bit | u_next_bit;
            x_state ^= ((t_low_bit ^ u_next_bit ^ v_low_bit) & (t_low_bit ^ u_low_bit)) & 1;

            if t_low_bit == u_low_bit {
                v_state >>= 1;
                if v_low_bit != 0 {
                    v_state ^= 0xB3D0;
                }
            }

            if t_low_bit == 0 {
                u_state >>= 1;
                if u_low_bit != 0 {
                    u_state ^= 0xFB10;
                }
            }

            t_state >>= 1;
            if t_low_bit != 0 {
                t_state ^= 0xA740;
            }

            accumulated_bit_count += 1;
            accumulator = (accumulator << 1) | x_state;
        }

        if accumulated_bit_count == 8 {
            *bootstrap_byte ^= accumulator;
            accumulated_bit_count = 0;
        }
    }
}

fn write_synthetic_apploader_body_bytes(
    disc_bytes: &mut [u8],
    apploader_code_offset: usize,
    apploader_code_size_bytes: usize,
    apploader_trailer_size_bytes: usize,
    apploader_function_table: GameCubeMachineApploaderEntryFunctionTable,
    close_return_value: u32,
) {
    for apploader_code_byte_index in 0..apploader_code_size_bytes {
        disc_bytes[apploader_code_offset + apploader_code_byte_index] = (apploader_code_byte_index % u8::MAX as usize) as u8;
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
        (0x80, 0x6129_3104),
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
        write_big_endian_u32(disc_bytes, apploader_code_offset + instruction_offset, instruction_word);
    }

    let apploader_trailer_offset = apploader_code_offset + apploader_code_size_bytes;
    for apploader_trailer_byte_index in 0..apploader_trailer_size_bytes {
        disc_bytes[apploader_trailer_offset + apploader_trailer_byte_index] = 0xC0 | ((apploader_trailer_byte_index % 0x20) as u8);
    }
}
