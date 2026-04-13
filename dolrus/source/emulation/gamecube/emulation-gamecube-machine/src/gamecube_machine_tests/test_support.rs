use common_filesystem::VirtualPath;
use emulation_common_disc::{DISC_HEADER_REQUIRED_BYTE_COUNT, DiscFormat};
use emulation_gamecube_loader::{GameCubeProgramLoadReport, GameCubeProgramLoadRequest, GameCubeProgramLoader};

pub(super) fn build_standard_gamecube_load_report() -> GameCubeProgramLoadReport {
    build_gamecube_load_report(None)
}

pub(super) fn build_gamecube_load_report_with_ipl() -> GameCubeProgramLoadReport {
    build_gamecube_load_report(Some([0xFE; 0x100]))
}

fn build_gamecube_load_report(ipl_bytes: Option<[u8; 0x100]>) -> GameCubeProgramLoadReport {
    let disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
    let mut load_request = GameCubeProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes);
    if let Some(ipl_bytes) = ipl_bytes.as_ref() {
        load_request = load_request.with_ipl_bytes(VirtualPath::new("firmware/gc-ipl.bin"), ipl_bytes);
    }

    GameCubeProgramLoader::build_load_report(load_request).unwrap()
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
    write_gamecube_boot_metadata(&mut disc_bytes);
    disc_bytes
}

fn write_gamecube_boot_metadata(disc_bytes: &mut Vec<u8>) {
    let main_dol_bytes = build_sample_main_dol_bytes();
    let apploader_total_byte_count = 0x18A0usize;
    let required_disc_byte_count = (0x2440 + apploader_total_byte_count)
        .max(0x4000 + 0x500)
        .max(0x3000 + main_dol_bytes.len());
    if disc_bytes.len() < required_disc_byte_count {
        disc_bytes.resize(required_disc_byte_count, 0);
    }

    write_big_endian_u32(disc_bytes, 0x420, 0x3000);
    write_big_endian_u32(disc_bytes, 0x424, 0x4000);
    write_big_endian_u32(disc_bytes, 0x428, 0x500);
    write_big_endian_u32(disc_bytes, 0x42C, 0x900);
    disc_bytes[0x2440..0x2450].copy_from_slice(&[
        b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
    ]);
    write_big_endian_u32(disc_bytes, 0x2450, 0x8120_0000);
    write_big_endian_u32(disc_bytes, 0x2454, 0x1800);
    write_big_endian_u32(disc_bytes, 0x2458, 0x80);
    disc_bytes[0x3000..0x3000 + main_dol_bytes.len()].copy_from_slice(&main_dol_bytes);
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
