use emulation_common_bus::BusDevice;

use crate::{GBA_DEBUG_BIOS_CHECKSUM, GBA_DS_BIOS_CHECKSUM, GBA_FIRMWARE_BIOS_BYTE_COUNT, GBA_OFFICIAL_BIOS_CHECKSUM, GbaFirmware, GbaFirmwareImageKind};

#[test]
fn rejects_bios_images_that_do_not_match_the_gba_bios_window_size() {
    let mut firmware = GbaFirmware::new();

    let load_error = firmware.load_bios_bytes(&[0x00; 4]).unwrap_err();

    assert_eq!(load_error.message(), "gba firmware BIOS expects exactly 16384 bytes but received 4");
}

#[test]
fn computes_bios_checksums_as_a_wrapping_sum_of_little_endian_words() {
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&0x1122_3344u32.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&0x5566_7788u32.to_le_bytes());

    let checksum = GbaFirmware::compute_checksum(&bios_bytes).unwrap();

    assert_eq!(checksum, 0x6688_AACC);
}

#[test]
fn classifies_known_mgba_bios_checksums_when_loading_firmware() {
    assert_eq!(
        load_firmware_with_checksum(GBA_OFFICIAL_BIOS_CHECKSUM)
            .bios_image_kind()
            .unwrap(),
        GbaFirmwareImageKind::OfficialGbaBios
    );
    assert_eq!(
        load_firmware_with_checksum(GBA_DS_BIOS_CHECKSUM)
            .bios_image_kind()
            .unwrap(),
        GbaFirmwareImageKind::OfficialNintendoDsBios
    );
    assert_eq!(
        load_firmware_with_checksum(GBA_DEBUG_BIOS_CHECKSUM)
            .bios_image_kind()
            .unwrap(),
        GbaFirmwareImageKind::KnownBrokenDebugBios
    );
}

#[test]
fn marks_unknown_bios_checksums_without_rejecting_the_image() {
    let firmware = load_firmware_with_checksum(0x1234_5678);

    assert!(firmware.bios_loaded());
    assert_eq!(firmware.bios_checksum(), Some(0x1234_5678));
    assert_eq!(firmware.bios_image_kind(), Some(GbaFirmwareImageKind::Unknown));
}

#[test]
fn exposes_loaded_bios_bytes_but_rejects_runtime_writes() {
    let mut firmware = GbaFirmware::new();
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
    bios_bytes[0x1234] = 0xAB;
    firmware.load_bios_bytes(&bios_bytes).unwrap();

    assert_eq!(firmware.read_u8(0x1234).unwrap(), 0xAB);

    let write_error = firmware.write_u8(0x1234, 0xCD).unwrap_err();

    assert_eq!(write_error.message(), "gba firmware BIOS is read-only at local address 0x00001234");
}

#[test]
fn returns_zeroed_bytes_before_a_bios_is_loaded() {
    let firmware = GbaFirmware::new();

    assert!(!firmware.bios_loaded());
    assert_eq!(firmware.read_u8(0x0020).unwrap(), 0x00);
}

fn load_firmware_with_checksum(checksum: u32) -> GbaFirmware {
    let mut firmware = GbaFirmware::new();
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&checksum.to_le_bytes());

    firmware.load_bios_bytes(&bios_bytes).unwrap();
    firmware
}
