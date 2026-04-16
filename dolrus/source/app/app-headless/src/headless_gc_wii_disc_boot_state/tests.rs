use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use emulation_common_disc::DISC_HEADER_REQUIRED_BYTE_COUNT;
use emulation_wii_loader::wii_synthetic_disc_fixture::{WiiEncryptedPartitionBootMetadataFixture, build_wii_disc_bytes};
use serde_json::Value;

use super::{HeadlessGcWiiDiscBootStateRequest, boot_gc_wii_disc_to_launch_state_and_format_output};

#[test]
fn boots_gamecube_direct_disc_media_to_the_main_dol_launch_boundary() {
    let temporary_directory = create_temporary_media_directory("gc-boot-state");
    let disc_file_path = temporary_directory.join("zelda.gcm");
    fs::write(&disc_file_path, build_gamecube_disc_bytes(*b"GZLE01", "The Wind Waker")).unwrap();

    let formatted_output =
        boot_gc_wii_disc_to_launch_state_and_format_output(&HeadlessGcWiiDiscBootStateRequest::new(disc_file_path.display().to_string())).unwrap();

    assert!(formatted_output.contains("Dolrus headless GC/Wii disc boot-state capture completed."));
    assert!(formatted_output.contains("format=GameCubeOpticalDisc"));
    assert!(formatted_output.contains("gamecube boot=OpticalDisc"));
    assert!(formatted_output.contains("gamecube main-dol entry=0x80003100 pc=0x80003100 lr=0x00000000"));
    assert!(formatted_output.contains("gamecube registers r1=0x816FFFF0 r2=0x00000000 r3=0x80003100 r13=0x00000000"));
    assert!(formatted_output.contains("gamecube machine-state privilege=supervisor instruction-relocation=no data-relocation=no"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn boots_gamecube_ipl_backed_media_to_the_main_dol_launch_boundary() {
    let temporary_directory = create_temporary_media_directory("gc-ipl-boot-state");
    let disc_file_path = temporary_directory.join("zelda.gcm");
    let ipl_file_path = temporary_directory.join("gc-ipl.bin");
    fs::write(&disc_file_path, build_gamecube_disc_bytes(*b"GZLE01", "The Wind Waker")).unwrap();
    fs::write(&ipl_file_path, build_sample_ipl_dump_bytes()).unwrap();

    let formatted_output = boot_gc_wii_disc_to_launch_state_and_format_output(
        &HeadlessGcWiiDiscBootStateRequest::new(disc_file_path.display().to_string()).with_gamecube_ipl_file_path(ipl_file_path.display().to_string()),
    )
    .unwrap();

    assert!(formatted_output.contains("gamecube boot=IplThenOpticalDisc"));
    assert!(formatted_output.contains(&format!("gamecube ipl provided=yes path={}", ipl_file_path.display())));
    assert!(formatted_output.contains("gamecube main-dol entry=0x80003100 pc=0x80003100 lr=0x00000000"));
    assert!(formatted_output.contains("gamecube registers r1=0x815EDCA8 r2=0x814B5B20 r3=0x80003100 r13=0x814B4FC0"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn boots_wii_disc_media_to_the_main_dol_launch_boundary_when_common_keys_are_available() {
    let temporary_directory = create_temporary_media_directory("wii-boot-state");
    let disc_file_path = temporary_directory.join("galaxy.iso");
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(WiiEncryptedPartitionBootMetadataFixture::new(
            common_key_bytes,
            title_key_bytes,
            0x0001_0000_524D_4745,
            1,
        )),
    );
    fs::write(&disc_file_path, disc_bytes).unwrap();

    let formatted_output = boot_gc_wii_disc_to_launch_state_and_format_output(
        &HeadlessGcWiiDiscBootStateRequest::new(disc_file_path.display().to_string()).with_wii_common_key(1, common_key_bytes),
    )
    .unwrap();

    assert!(formatted_output.contains("format=WiiOpticalDisc"));
    assert!(formatted_output.contains("wii decrypted-data available=yes common-key-indexes=1"));
    assert!(formatted_output.contains("wii main-dol entry=0x80003100 pc=0x80003100 lr=0x00000000"));
    assert!(formatted_output.contains("wii registers r1=0x816FFFF0 r3=0x80003100"));
    assert!(formatted_output.contains("wii machine-state privilege=supervisor instruction-relocation=no data-relocation=no"));

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn writes_a_gamecube_boot_state_launch_capture_json_artifact_when_requested() {
    let temporary_directory = create_temporary_media_directory("gc-boot-state-capture");
    let disc_file_path = temporary_directory.join("zelda.gcm");
    let launch_capture_file_path = temporary_directory.join("captures").join("boot-state.json");
    fs::write(&disc_file_path, build_gamecube_disc_bytes(*b"GZLE01", "The Wind Waker")).unwrap();

    let formatted_output = boot_gc_wii_disc_to_launch_state_and_format_output(
        &HeadlessGcWiiDiscBootStateRequest::new(disc_file_path.display().to_string())
            .with_launch_capture_json_file_path(launch_capture_file_path.display().to_string()),
    )
    .unwrap();
    let launch_capture_json: Value = serde_json::from_str(&fs::read_to_string(&launch_capture_file_path).unwrap()).unwrap();

    assert!(formatted_output.contains(&format!("\nlaunch-capture-output path={} format=json", launch_capture_file_path.display())));
    assert_eq!(launch_capture_json["captureFormatVersion"], 1);
    assert_eq!(launch_capture_json["consoleName"], "GameCube");
    assert_eq!(launch_capture_json["discFilePath"], disc_file_path.display().to_string());
    assert_eq!(launch_capture_json["boot"]["bootPath"], "OpticalDisc");
    assert_eq!(launch_capture_json["boot"]["maximumApploaderCallbackInstructionCount"], 256);
    assert_eq!(launch_capture_json["launch"]["entryPointAddressHex"], "0x80003100");
    assert_eq!(launch_capture_json["launch"]["programCounterHex"], "0x80003100");
    assert_eq!(launch_capture_json["launch"]["linkRegisterHex"], "0x00000000");
    assert_eq!(launch_capture_json["launch"]["registers"][0]["name"], "r1");
    assert_eq!(launch_capture_json["launch"]["registers"][0]["valueHex"], "0x816FFFF0");
    assert_eq!(launch_capture_json["launch"]["machineState"]["privilegeLevel"], "supervisor");
    assert_eq!(launch_capture_json["gamecube"]["iplProvided"], false);
    assert!(launch_capture_json.get("wii").is_none());

    fs::remove_dir_all(&temporary_directory).unwrap();
}

#[test]
fn writes_a_wii_boot_state_launch_capture_json_artifact_when_requested() {
    let temporary_directory = create_temporary_media_directory("wii-boot-state-capture");
    let disc_file_path = temporary_directory.join("galaxy.iso");
    let launch_capture_file_path = temporary_directory.join("captures").join("boot-state.json");
    let common_key_bytes = [0x42; 16];
    let title_key_bytes = [0x24; 16];
    let disc_bytes = build_wii_disc_bytes(
        *b"RMGE01",
        "Mario Galaxy",
        &[(0x50000, 0)],
        Some(WiiEncryptedPartitionBootMetadataFixture::new(
            common_key_bytes,
            title_key_bytes,
            0x0001_0000_524D_4745,
            1,
        )),
    );
    fs::write(&disc_file_path, disc_bytes).unwrap();

    let formatted_output = boot_gc_wii_disc_to_launch_state_and_format_output(
        &HeadlessGcWiiDiscBootStateRequest::new(disc_file_path.display().to_string())
            .with_wii_common_key(1, common_key_bytes)
            .with_launch_capture_json_file_path(launch_capture_file_path.display().to_string()),
    )
    .unwrap();
    let launch_capture_json: Value = serde_json::from_str(&fs::read_to_string(&launch_capture_file_path).unwrap()).unwrap();

    assert!(formatted_output.contains(&format!("\nlaunch-capture-output path={} format=json", launch_capture_file_path.display())));
    assert_eq!(launch_capture_json["captureFormatVersion"], 1);
    assert_eq!(launch_capture_json["consoleName"], "Wii");
    assert_eq!(launch_capture_json["boot"]["bootPath"], "OpticalDisc");
    assert_eq!(launch_capture_json["launch"]["entryPointAddressHex"], "0x80003100");
    assert_eq!(launch_capture_json["launch"]["programCounterHex"], "0x80003100");
    assert_eq!(launch_capture_json["launch"]["registers"][0]["name"], "r1");
    assert_eq!(launch_capture_json["launch"]["registers"][1]["name"], "r3");
    assert_eq!(launch_capture_json["wii"]["decryptedDataAvailable"], true);
    assert_eq!(launch_capture_json["wii"]["commonKeyIndexes"][0], 1);
    assert_eq!(launch_capture_json["wii"]["dataPartition"]["partitionOffsetHex"], "0x00050000");
    assert_eq!(launch_capture_json["wii"]["dataPartition"]["titleIdHex"], "0x10000524D4745");
    assert!(launch_capture_json.get("gamecube").is_none());

    fs::remove_dir_all(&temporary_directory).unwrap();
}

fn create_temporary_media_directory(test_name: &str) -> PathBuf {
    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let temporary_directory = std::env::temp_dir().join(format!(
        "dolrus-app-headless-gc-wii-boot-state-{test_name}-{}-{unique_suffix}",
        std::process::id()
    ));

    if temporary_directory.exists() {
        fs::remove_dir_all(&temporary_directory).unwrap();
    }
    fs::create_dir_all(&temporary_directory).unwrap();

    temporary_directory
}

fn build_gamecube_disc_bytes(
    disc_id_bytes: [u8; 6],
    game_title_text: &str,
) -> Vec<u8> {
    let mut disc_bytes = vec![0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
    disc_bytes[..disc_id_bytes.len()].copy_from_slice(&disc_id_bytes);
    disc_bytes[0x06] = 1;
    disc_bytes[0x07] = 2;
    disc_bytes[0x08] = 1;
    disc_bytes[0x09] = 4;
    disc_bytes[0x1C..0x20].copy_from_slice(&0xC233_9F3Du32.to_be_bytes());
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

    disc_bytes[0x440..0x2440].copy_from_slice(&build_sample_bi2_bytes());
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
    write_synthetic_apploader_body_bytes(disc_bytes, 0x2460, 0x1800, 0x80);
    disc_bytes[0x3000..0x3000 + main_dol_bytes.len()].copy_from_slice(&main_dol_bytes);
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
    dol_bytes[0x100..0x148].copy_from_slice(&build_sample_text_section_bytes());
    dol_bytes[0x148..0x14E].copy_from_slice(&[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
    dol_bytes
}

fn build_sample_text_section_bytes() -> [u8; 0x48] {
    let mut text_section_bytes = [0; 0x48];
    for (instruction_offset, instruction_word) in [
        (0x00usize, 0x7D88_02A6u32),
        (0x04, 0x3C20_816F),
        (0x08, 0x6021_FFF0),
        (0x0C, 0x3861_0010),
        (0x10, 0x6464_0001),
        (0x14, 0x6084_2345),
        (0x18, 0x3CC0_8000),
        (0x1C, 0x60C6_31FC),
        (0x20, 0x9486_0004),
        (0x24, 0x3906_FFFC),
        (0x28, 0x84E8_0004),
        (0x2C, 0x7CCB_3378),
        (0x30, 0x8D2B_0004),
        (0x34, 0x9D2B_0001),
        (0x38, 0xA546_0004),
        (0x3C, 0xB543_0002),
        (0x40, 0x7D88_03A6),
        (0x44, 0x4E80_0020),
    ] {
        write_big_endian_u32(&mut text_section_bytes, instruction_offset, instruction_word);
    }
    text_section_bytes
}

fn build_sample_ipl_dump_bytes() -> Vec<u8> {
    let mut raw_ipl_dump_bytes = vec![0xAA; 0x100];
    let mut encrypted_bootstrap_bytes = (0..0x100)
        .map(|byte_index| byte_index as u8)
        .collect::<Vec<_>>();
    descramble_ipl_bootstrap_bytes(&mut encrypted_bootstrap_bytes);
    raw_ipl_dump_bytes.extend_from_slice(&encrypted_bootstrap_bytes);
    raw_ipl_dump_bytes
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
) {
    for apploader_code_byte_index in 0..apploader_code_size_bytes {
        disc_bytes[apploader_code_offset + apploader_code_byte_index] = (apploader_code_byte_index % u8::MAX as usize) as u8;
    }

    for (instruction_offset, instruction_word) in [
        (0x00usize, 0x3CE0_8120u32),
        (0x04, 0x60E7_0040),
        (0x08, 0x3D00_8120),
        (0x0C, 0x6108_0060),
        (0x10, 0x3D20_8120),
        (0x14, 0x6129_00A0),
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
        (0xA0, 0x3C60_8000),
        (0xA4, 0x6063_3100),
        (0xA8, 0x4E80_0020),
    ] {
        write_big_endian_u32(disc_bytes, apploader_code_offset + instruction_offset, instruction_word);
    }

    let apploader_trailer_offset = apploader_code_offset + apploader_code_size_bytes;
    for apploader_trailer_byte_index in 0..apploader_trailer_size_bytes {
        disc_bytes[apploader_trailer_offset + apploader_trailer_byte_index] = 0xC0 | ((apploader_trailer_byte_index % 0x20) as u8);
    }
}

fn write_big_endian_u32(
    destination_bytes: &mut [u8],
    offset: usize,
    value: u32,
) {
    destination_bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}
