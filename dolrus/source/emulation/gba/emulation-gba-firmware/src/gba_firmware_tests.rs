use emulation_common_bus::BusDevice;

use crate::{
    GBA_DEBUG_BIOS_CHECKSUM, GBA_DS_BIOS_CHECKSUM, GBA_FIRMWARE_BIOS_BYTE_COUNT, GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD,
    GBA_FIRMWARE_HLE_IRQ_RETURN_PREFETCH_WORD, GBA_FIRMWARE_HLE_SOFTWARE_INTERRUPT_PREFETCH_WORD, GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS,
    GBA_OFFICIAL_BIOS_CHECKSUM, GbaFirmware, GbaFirmwareImageKind,
};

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

#[test]
fn latches_arm_prefetch_words_for_cpu_visible_bios_reads() {
    let mut firmware = GbaFirmware::new();
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
    bios_bytes[0x0004..0x0008].copy_from_slice(&0xAABB_CCDDu32.to_le_bytes());
    firmware.load_bios_bytes(&bios_bytes).unwrap();

    firmware.latch_sequential_prefetch_word(0x0000, 4).unwrap();

    assert_eq!(firmware.read_cpu_visible_word_aligned(0x0000, false).unwrap(), 0xAABB_CCDD);
    assert_eq!(
        firmware
            .read_cpu_visible_halfword_aligned(0x0002, false)
            .unwrap(),
        0xAABB
    );
    assert_eq!(firmware.read_cpu_visible_u8(0x0001, false).unwrap(), 0xCC);
}

#[test]
fn wraps_thumb_prefetch_reads_within_the_bios_window() {
    let mut firmware = GbaFirmware::new();
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0002].copy_from_slice(&0xBEEFu16.to_le_bytes());
    firmware.load_bios_bytes(&bios_bytes).unwrap();

    firmware
        .latch_sequential_prefetch_word((GBA_FIRMWARE_BIOS_BYTE_COUNT - 2) as u32, 2)
        .unwrap();

    assert_eq!(firmware.read_cpu_visible_word_aligned(0x0000, false).unwrap(), 0x0000_BEEF);
    assert_eq!(
        firmware
            .read_cpu_visible_halfword_aligned(0x0000, false)
            .unwrap(),
        0xBEEF
    );
}

#[test]
fn missing_bios_execution_reads_expose_the_hle_irq_vector_and_trampoline_bytes() {
    let firmware = GbaFirmware::new();

    assert_eq!(firmware.read_cpu_visible_word_aligned(0x0018, true).unwrap(), 0xEA00_0059);
    assert_eq!(firmware.read_cpu_visible_word_aligned(0x0184, true).unwrap(), 0xE92D_500F);
    assert_eq!(firmware.read_cpu_visible_word_aligned(0x0188, true).unwrap(), 0xE3A0_0301);
    assert_eq!(firmware.read_cpu_visible_word_aligned(0x0190, true).unwrap(), 0xE510_F004);
    assert_eq!(firmware.read_cpu_visible_word_aligned(0x0194, true).unwrap(), 0xE8BD_500F);
    assert_eq!(firmware.read_cpu_visible_word_aligned(0x0198, true).unwrap(), 0xE25E_F004);
    assert_eq!(
        firmware
            .read_cpu_visible_word_aligned(GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS, true)
            .unwrap(),
        0xE12F_FF1E
    );
    assert_eq!(firmware.read_cpu_visible_word_aligned(0x0200, true).unwrap(), 0x0000_0000);
}

#[test]
fn missing_bios_execution_prefetch_uses_the_hle_irq_trampoline_bytes() {
    let mut firmware = GbaFirmware::new();

    firmware.latch_sequential_prefetch_word(0x0184, 4).unwrap();

    assert_eq!(firmware.read_cpu_visible_word_aligned(0x0000, false).unwrap(), 0xE3A0_0301);
}

#[test]
fn hle_software_interrupt_prefetch_exposes_the_expected_non_bios_bios_window_pattern() {
    let mut firmware = GbaFirmware::new();

    firmware.latch_hle_software_interrupt_prefetch_word();

    assert_eq!(
        firmware.read_cpu_visible_word_aligned(0x0BB0, false).unwrap(),
        GBA_FIRMWARE_HLE_SOFTWARE_INTERRUPT_PREFETCH_WORD
    );
    assert_eq!(
        firmware
            .read_cpu_visible_halfword_aligned(0x0BB0, false)
            .unwrap(),
        0x2004
    );
    assert_eq!(
        firmware
            .read_cpu_visible_halfword_aligned(0x0BB2, false)
            .unwrap(),
        0x2004
    );
    assert_eq!(
        firmware
            .read_cpu_visible_halfword_aligned(0x0492, false)
            .unwrap(),
        0x2004
    );
}

#[test]
fn hle_irq_prefetch_words_expose_the_official_irq_bios_window_patterns() {
    let mut firmware = GbaFirmware::new();

    firmware.latch_prefetch_word(GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD);
    assert_eq!(
        firmware.read_cpu_visible_word_aligned(0x0014, false).unwrap(),
        GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD
    );

    firmware.latch_prefetch_word(GBA_FIRMWARE_HLE_IRQ_RETURN_PREFETCH_WORD);
    assert_eq!(
        firmware.read_cpu_visible_word_aligned(0x0014, false).unwrap(),
        GBA_FIRMWARE_HLE_IRQ_RETURN_PREFETCH_WORD
    );
}

fn load_firmware_with_checksum(checksum: u32) -> GbaFirmware {
    let mut firmware = GbaFirmware::new();
    let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&checksum.to_le_bytes());

    firmware.load_bios_bytes(&bios_bytes).unwrap();
    firmware
}
