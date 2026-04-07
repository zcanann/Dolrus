use emulation_common_bus::BusDevice;

use super::test_support::{
    advance_e_reader_scanline, build_test_rom, e_reader_begin_serial_session, e_reader_end_serial_session, e_reader_read_serial_bits,
    e_reader_read_serial_byte, e_reader_select_serial_register, e_reader_write_serial_bits, e_reader_write_serial_byte, reset_e_reader,
    set_e_reader_scan_enabled, write_e_reader_control0, write_e_reader_control1,
};
use crate::gba_cartridge_e_reader::GbaCartridgeEReader;
use crate::{GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT, GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GbaCartridge, GbaCartridgeSaveType};

#[test]
fn can_provision_e_reader_for_flash1m_cartridges() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    assert!(cartridge.provisioned_e_reader());
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_D000)
            .unwrap(),
        GbaCartridgeEReader::calibration_template()[0]
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_E000)
            .unwrap(),
        GbaCartridgeEReader::calibration_template()[0]
    );
}

#[test]
fn rejects_e_reader_provisioning_without_flash1m_save_storage() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let provision_error = cartridge.provision_e_reader(true).unwrap_err();

    assert_eq!(
        provision_error.message(),
        "gba cartridge e-reader provisioning requires Flash1M save storage to be provisioned first"
    );
}

#[test]
fn backfills_blank_loaded_flash1m_save_bytes_with_e_reader_calibration_data() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let save_bytes = vec![0xFF; 0x0002_0000];

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&save_bytes).unwrap();
    cartridge.provision_e_reader(true).unwrap();

    let template = GbaCartridgeEReader::calibration_template();
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_D000 + template.len() as u32 - 1)
            .unwrap(),
        *template.last().unwrap()
    );
}

#[test]
fn routes_e_reader_rom_and_flash_register_accesses_through_the_cartridge() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    let mut queued_scanline_block = [0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT];
    queued_scanline_block[0] = 0xABCD;
    cartridge
        .queue_e_reader_scan_card(vec![queued_scanline_block])
        .unwrap();
    set_e_reader_scan_enabled(&mut cartridge, true);

    cartridge.write_u8(0x00F8_0000, 0x07).unwrap();
    assert_eq!(cartridge.read_u8(0x00F8_0000).unwrap(), 0x07);
    assert_eq!(cartridge.read_u8(0x00FC_0000).unwrap(), 0xCD);
    assert_eq!(cartridge.read_u8(0x00FC_0001).unwrap(), 0xAB);

    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0, 0x52)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1, 0x32)
        .unwrap();
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0)
            .unwrap(),
        0x52
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1)
            .unwrap(),
        0xB2
    );

    cartridge.write_u8(0x00FA_0000, 0x02).unwrap();
    assert_eq!(cartridge.read_u8(0x00FA_0000).unwrap(), 0x04);
}

#[test]
fn supports_e_reader_serial_register_reads_and_writes() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x5C);
}

#[test]
fn ignores_writes_to_read_only_e_reader_serial_registers() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x57);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x57);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x00);
}

#[test]
fn reads_zero_from_non_existent_e_reader_serial_registers_instead_of_panicking() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_select_serial_register(&mut cartridge, 0x5B);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x00);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x00);
}

#[test]
fn restarting_an_e_reader_serial_session_after_an_aborted_byte_discards_stale_bits() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_bits(&mut cartridge, 0xF0, 4);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    set_e_reader_scan_enabled(&mut cartridge, true);
    set_e_reader_scan_enabled(&mut cartridge, false);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_a_high_clock_phase_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    write_e_reader_control0(&mut cartridge, 0x07);
    write_e_reader_control0(&mut cartridge, 0x18);
    write_e_reader_control0(&mut cartridge, 0x08);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scanline_control_interrupts_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    advance_e_reader_scanline(&mut cartridge);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scanline_control_interrupts_a_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    write_e_reader_control1(&mut cartridge, 0x00);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scanline_control_interrupts_a_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_bits(&mut cartridge, 0x10, 3);
    write_e_reader_control1(&mut cartridge, 0x00);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scanline_control_interrupts_a_high_clock_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    write_e_reader_control0(&mut cartridge, 0x07);
    write_e_reader_control1(&mut cartridge, 0x00);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scanline_control_interrupts_a_high_clock_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    write_e_reader_control0(&mut cartridge, 0x02);
    write_e_reader_control1(&mut cartridge, 0x00);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_a_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    assert_eq!(e_reader_read_serial_bits(&mut cartridge, 3), 0x02);
    write_e_reader_control0(&mut cartridge, 0x02);
    write_e_reader_control0(&mut cartridge, 0x18);
    write_e_reader_control0(&mut cartridge, 0x08);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_a_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_bits(&mut cartridge, 0x10, 3);
    set_e_reader_scan_enabled(&mut cartridge, true);
    set_e_reader_scan_enabled(&mut cartridge, false);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_a_high_clock_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    write_e_reader_control0(&mut cartridge, 0x07);
    set_e_reader_scan_enabled(&mut cartridge, true);
    set_e_reader_scan_enabled(&mut cartridge, false);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_scan_control_interrupts_a_high_clock_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    write_e_reader_control0(&mut cartridge, 0x02);
    set_e_reader_scan_enabled(&mut cartridge, true);
    set_e_reader_scan_enabled(&mut cartridge, false);

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_reset_interrupts_a_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_bits(&mut cartridge, 0x10, 3);

    reset_e_reader(&mut cartridge);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0)
            .unwrap(),
        0x00
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1)
            .unwrap(),
        0x80
    );

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_reset_interrupts_a_high_clock_partial_write_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    write_e_reader_control0(&mut cartridge, 0x07);

    reset_e_reader(&mut cartridge);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0)
            .unwrap(),
        0x00
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1)
            .unwrap(),
        0x80
    );

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_reset_interrupts_a_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    assert_eq!(e_reader_read_serial_bits(&mut cartridge, 3), 0x02);

    reset_e_reader(&mut cartridge);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0)
            .unwrap(),
        0x00
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1)
            .unwrap(),
        0x80
    );

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}

#[test]
fn restarting_an_e_reader_serial_session_after_reset_interrupts_a_high_clock_partial_read_discards_stale_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0xA5);
    e_reader_write_serial_byte(&mut cartridge, 0x5C);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xA5);
    write_e_reader_control0(&mut cartridge, 0x02);

    reset_e_reader(&mut cartridge);
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0)
            .unwrap(),
        0x00
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB1)
            .unwrap(),
        0x80
    );

    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x22);
    e_reader_write_serial_byte(&mut cartridge, 0x10);
    e_reader_write_serial_byte(&mut cartridge, 0x3C);
    e_reader_write_serial_byte(&mut cartridge, 0xC3);
    e_reader_end_serial_session(&mut cartridge);

    e_reader_select_serial_register(&mut cartridge, 0x10);
    e_reader_begin_serial_session(&mut cartridge);
    e_reader_write_serial_byte(&mut cartridge, 0x23);

    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0x3C);
    assert_eq!(e_reader_read_serial_byte(&mut cartridge), 0xC3);
}
