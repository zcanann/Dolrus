use emulation_common_bus::BusDevice;

use super::test_support::{
    GBA_RTC_SECOND_CYCLE_COUNT, begin_eeprom_read, build_test_persistent_rtc_save_bytes, build_test_rom, build_test_rtc_rom, expected_open_bus_byte,
    read_eeprom_block, write_eeprom_block,
};
use crate::GbaCartridgeEepromCommandState;
use crate::gba_cartridge_eeprom_save_device::GBA_EEPROM_SETTLE_CYCLES;
use crate::{
    GBA_CARTRIDGE_HEADER_BYTE_COUNT, GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GbaCartridge, GbaCartridgeHeader, GbaCartridgeRomLoadPlan, GbaCartridgeSaveType,
};

#[test]
fn loads_header_fields_from_rom_bytes() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    let header = cartridge.header().unwrap();

    assert_eq!(header.entry_instruction(), 0xEA00_0000);
    assert_eq!(header.game_title_text(), "TEST GAME");
    assert_eq!(header.game_code_text(), "ABCE");
    assert_eq!(header.maker_code_text(), "01");
    assert_eq!(header.fixed_value(), 0x96);
    assert_eq!(header.software_version(), 3);
    assert!(header.has_valid_complement_check());
}

#[test]
fn reports_invalid_header_complement_checks_without_rejecting_the_rom() {
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x00BD] ^= 0x5A;

    let header = GbaCartridgeHeader::from_rom_bytes(&rom_bytes).unwrap();

    assert!(!header.has_valid_complement_check());
}

#[test]
fn mirrors_one_mebibyte_roms_four_times() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0010_0000);
    rom_bytes[0x0001_2345] = 0x6C;
    rom_bytes[0x000F_FFFE] = 0xA7;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.pristine_rom_byte_count(), 0x0010_0000);
    assert_eq!(cartridge.visible_rom_byte_count(), 0x0040_0000);
    assert_eq!(cartridge.read_rom_u8(0x0001_2345).unwrap(), 0x6C);
    assert_eq!(cartridge.read_rom_u8(0x0011_2345).unwrap(), 0x6C);
    assert_eq!(cartridge.read_rom_u8(0x002F_FFFE).unwrap(), 0xA7);
    assert_eq!(cartridge.read_rom_u8(0x003F_FFFE).unwrap(), 0xA7);
}

#[test]
fn owned_rom_load_plans_match_borrowed_rom_load_plans() {
    let mut rom_bytes = build_test_rtc_rom(0x0020_0000);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");

    let borrowed_plan = GbaCartridgeRomLoadPlan::from_rom_bytes(&rom_bytes).unwrap();
    let owned_plan = GbaCartridgeRomLoadPlan::from_rom_byte_vec(rom_bytes).unwrap();

    assert_eq!(owned_plan.detected_rtc_gpio(), borrowed_plan.detected_rtc_gpio());
    assert_eq!(owned_plan.detected_save_type(), borrowed_plan.detected_save_type());
    assert_eq!(owned_plan.header(), borrowed_plan.header());
    assert_eq!(owned_plan.pristine_rom_byte_count(), borrowed_plan.pristine_rom_byte_count());
    assert_eq!(owned_plan.visible_rom_byte_count(), borrowed_plan.visible_rom_byte_count());
}

#[test]
fn owned_classic_nes_load_plans_keep_four_mebibyte_visible_mirror() {
    let mut rom_bytes = build_test_rom(0x0010_0000);
    rom_bytes[0x0001_2345] = 0x6C;
    rom_bytes[0x000F_FFFE] = 0xA7;
    let rom_load_plan = GbaCartridgeRomLoadPlan::from_rom_byte_vec(rom_bytes).unwrap();
    let mut cartridge = GbaCartridge::new();

    cartridge.load_rom_plan(&rom_load_plan).unwrap();

    assert_eq!(cartridge.pristine_rom_byte_count(), 0x0010_0000);
    assert_eq!(cartridge.visible_rom_byte_count(), 0x0040_0000);
    assert_eq!(cartridge.read_rom_u8(0x0001_2345).unwrap(), 0x6C);
    assert_eq!(cartridge.read_rom_u8(0x0011_2345).unwrap(), 0x6C);
    assert_eq!(cartridge.read_rom_u8(0x002F_FFFE).unwrap(), 0xA7);
    assert_eq!(cartridge.read_rom_u8(0x003F_FFFE).unwrap(), 0xA7);
}

#[test]
fn detects_standard_save_type_signatures_from_rom_bytes() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0002_0000);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.detected_save_type(), Some(GbaCartridgeSaveType::Eeprom));
}

#[test]
fn prefers_flash1m_over_generic_flash_signatures_when_both_are_present() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0002_0000);
    rom_bytes[0x0100..0x0107].copy_from_slice(b"FLASH_V");
    rom_bytes[0x0120..0x0129].copy_from_slice(b"FLASH1M_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.detected_save_type(), Some(GbaCartridgeSaveType::Flash1M));
}

#[test]
fn leaves_save_type_undetected_when_no_standard_signature_is_present() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0002_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.detected_save_type(), None);
}

#[test]
fn detects_rtc_gpio_signatures_from_rom_bytes() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0002_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert!(cartridge.detected_rtc_gpio());
    assert!(cartridge.provisioned_rtc_gpio());
}

#[test]
fn returns_open_bus_bytes_past_the_loaded_rom_size() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0002_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.read_rom_u8(0x0004_3210).unwrap(), expected_open_bus_byte(0x0004_3210));
    assert_eq!(cartridge.read_rom_u8(0x0004_3211).unwrap(), expected_open_bus_byte(0x0004_3211));
}

#[test]
fn reads_aligned_halfwords_and_words_directly_from_rom_bytes() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0002_0000);
    rom_bytes[0x1234] = 0x5A;
    rom_bytes[0x1235] = 0xC3;
    rom_bytes[0x1236] = 0x17;
    rom_bytes[0x1237] = 0xE4;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.read_rom_halfword_aligned(0x0000_1234).unwrap(), 0xC35A);
    assert_eq!(cartridge.read_rom_word_aligned(0x0000_1234).unwrap(), 0xE417_C35A);
}

#[test]
fn exposes_common_case_visible_rom_byte_ranges() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0002_0000);
    rom_bytes[0x1234..0x1238].copy_from_slice(&[0x5A, 0xC3, 0x17, 0xE4]);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(cartridge.read_common_case_rom_bytes(0x0000_1234, 4).unwrap(), &[0x5A, 0xC3, 0x17, 0xE4]);
    assert_eq!(cartridge.read_common_case_rom_bytes(0x0001_FFFE, 4), None);
}

#[test]
fn composes_open_bus_bytes_for_aligned_reads_past_visible_rom_size() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0002_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(
        cartridge.read_rom_halfword_aligned(0x0004_3210).unwrap(),
        u16::from_le_bytes([
            expected_open_bus_byte(0x0004_3210),
            expected_open_bus_byte(0x0004_3211)
        ])
    );
    assert_eq!(
        cartridge.read_rom_word_aligned(0x0004_3210).unwrap(),
        u32::from_le_bytes([
            expected_open_bus_byte(0x0004_3210),
            expected_open_bus_byte(0x0004_3211),
            expected_open_bus_byte(0x0004_3212),
            expected_open_bus_byte(0x0004_3213),
        ])
    );
}

#[test]
fn composes_mixed_visible_and_open_bus_bytes_for_aligned_reads_at_the_visible_rom_edge() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0002_0001);
    rom_bytes[0x0002_0000] = 0x5A;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    assert_eq!(
        cartridge.read_rom_halfword_aligned(0x0002_0000).unwrap(),
        u16::from_le_bytes([0x5A, expected_open_bus_byte(0x0002_0001)])
    );
    assert_eq!(
        cartridge.read_rom_word_aligned(0x0002_0000).unwrap(),
        u32::from_le_bytes([
            0x5A,
            expected_open_bus_byte(0x0002_0001),
            expected_open_bus_byte(0x0002_0002),
            expected_open_bus_byte(0x0002_0003),
        ])
    );
}

#[test]
fn routes_aligned_gpio_window_reads_through_gpio_registers() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rtc_rom(0x0002_0000);
    rom_bytes[0x00C4] = 0xAA;
    rom_bytes[0x00C5] = 0xBB;
    rom_bytes[0x00C6] = 0xCC;
    rom_bytes[0x00C7] = 0xDD;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let expected_halfword = u16::from_le_bytes([cartridge.gpio_data_register_value().unwrap(), 0]);
    let expected_word = u32::from_le_bytes([
        cartridge.gpio_data_register_value().unwrap(),
        0,
        cartridge.gpio_direction_register_value().unwrap(),
        0,
    ]);

    assert_eq!(cartridge.read_rom_halfword_aligned(0x0000_00C4).unwrap(), expected_halfword);
    assert_eq!(cartridge.read_rom_word_aligned(0x0000_00C4).unwrap(), expected_word);
}

#[test]
fn ignores_runtime_writes_to_the_rom_window() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let expected_value = cartridge.read_u8(0x0000_0100).unwrap();

    cartridge.write_u8(0x0000_0100, 0xAA).unwrap();

    assert_eq!(cartridge.read_u8(0x0000_0100).unwrap(), expected_value);
}

#[test]
fn routes_sram_backed_save_window_accesses_through_the_cartridge() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_1234, 0x5A)
        .unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_1234)
            .unwrap(),
        0x5A
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_9234)
            .unwrap(),
        0x5A
    );
}

#[test]
fn loads_sram_save_bytes_after_the_rom_and_exports_them_unchanged() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    let mut save_bytes = vec![0xFF; 0x0000_8000];
    rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");
    save_bytes[0x1234] = 0x5A;
    save_bytes[0x7FFF] = 0xC3;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&save_bytes).unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_1234)
            .unwrap(),
        0x5A
    );
    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFFF)
            .unwrap(),
        0xC3
    );
    assert_eq!(cartridge.save_bytes(), Some(save_bytes));
}

#[test]
fn loads_rtc_backed_flash_save_bytes_with_an_appended_rtc_trailer() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);
    let rtc_time_bytes = [0x24, 0x12, 0x31, 0x02, 0x23, 0x59, 0x58];
    let mut persistent_save_bytes = build_test_persistent_rtc_save_bytes(0x0002_0000, 0x40, rtc_time_bytes, GBA_RTC_SECOND_CYCLE_COUNT - 1);
    persistent_save_bytes[0x1234] = 0x5A;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&persistent_save_bytes).unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_1234)
            .unwrap(),
        0x5A
    );
    assert_eq!(cartridge.rtc_control(), Some(0x40));
    assert_eq!(cartridge.rtc_time_bytes(), Some(rtc_time_bytes));
    assert_eq!(cartridge.save_bytes(), Some(persistent_save_bytes.clone()));

    cartridge.advance_rtc_cycles(1);

    let mut expected_persistent_save_bytes = persistent_save_bytes;
    expected_persistent_save_bytes[0x0002_0000 + 6] = 0x59;
    expected_persistent_save_bytes[0x0002_0000 + 8..0x0002_0010].copy_from_slice(&0u64.to_le_bytes());
    assert_eq!(cartridge.rtc_time_bytes(), Some([0x24, 0x12, 0x31, 0x02, 0x23, 0x59, 0x59]));
    assert_eq!(cartridge.save_bytes(), Some(expected_persistent_save_bytes));
}

#[test]
fn test_only_rom_replacement_preserves_loaded_save_and_rtc_hardware_state() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);
    let rtc_time_bytes = [0x24, 0x12, 0x31, 0x02, 0x23, 0x59, 0x58];
    let persistent_save_bytes = build_test_persistent_rtc_save_bytes(0x0002_0000, 0x40, rtc_time_bytes, GBA_RTC_SECOND_CYCLE_COUNT - 1);
    let mut replacement_rom_bytes = rom_bytes.clone();
    replacement_rom_bytes[0x0200] = 0x5A;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&persistent_save_bytes).unwrap();
    cartridge
        .replace_rom_bytes_preserving_hardware_state_for_testing(&replacement_rom_bytes)
        .unwrap();

    assert_eq!(cartridge.read_rom_u8(0x0000_0200).unwrap(), 0x5A);
    assert_eq!(cartridge.rtc_control(), Some(0x40));
    assert_eq!(cartridge.rtc_time_bytes(), Some(rtc_time_bytes));
    assert_eq!(cartridge.save_bytes(), Some(persistent_save_bytes));
    assert!(cartridge.provisioned_rtc_gpio());
}

#[test]
fn writes_back_12_hour_rtc_persistent_save_bytes_with_midnight_rollover() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);
    let persistent_save_bytes = build_test_persistent_rtc_save_bytes(0x0002_0000, 0x00, [0x24, 0x12, 0x31, 0x02, 0x91, 0x59, 0x59], 0);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&persistent_save_bytes).unwrap();
    cartridge.advance_rtc_cycles(GBA_RTC_SECOND_CYCLE_COUNT);

    let mut expected_persistent_save_bytes = vec![0xFF; 0x0002_0000];
    expected_persistent_save_bytes.extend_from_slice(&[0x25, 0x01, 0x01, 0x03, 0x00, 0x00, 0x00]);
    expected_persistent_save_bytes.push(0x00);
    expected_persistent_save_bytes.extend_from_slice(&0u64.to_le_bytes());

    assert_eq!(cartridge.rtc_control(), Some(0x00));
    assert_eq!(cartridge.rtc_time_bytes(), Some([0x25, 0x01, 0x01, 0x03, 0x00, 0x00, 0x00]));
    assert_eq!(cartridge.save_bytes(), Some(expected_persistent_save_bytes));
}

#[test]
fn upgrades_legacy_rtc_backed_save_bytes_into_persistent_writeback_bytes() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rtc_rom(0x0020_0000);
    let mut legacy_save_bytes = vec![0xFF; 0x0002_0000];
    legacy_save_bytes[0x4567] = 0xC3;

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&legacy_save_bytes).unwrap();

    let mut expected_persistent_save_bytes = legacy_save_bytes.clone();
    expected_persistent_save_bytes.extend_from_slice(&[0x00, 0x01, 0x01, 0x06, 0x00, 0x00, 0x00]);
    expected_persistent_save_bytes.push(0x40);
    expected_persistent_save_bytes.extend_from_slice(&0u64.to_le_bytes());

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_4567)
            .unwrap(),
        0xC3
    );
    assert_eq!(cartridge.save_bytes(), Some(expected_persistent_save_bytes));
}

#[test]
fn leaves_eeprom_backed_save_window_reads_open_bus_like() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0000, 0x5A)
        .unwrap();

    assert_eq!(
        cartridge
            .read_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_0000)
            .unwrap(),
        0xFF
    );
}

#[test]
fn supports_eeprom_command_stream_reads_and_writes() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    let expected_block_bytes = [0xDE, 0xAD, 0xBE, 0xEF, 0x11, 0x22, 0x33, 0x44];
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    write_eeprom_block(&mut cartridge, 0x0003, 6, expected_block_bytes);
    begin_eeprom_read(&mut cartridge, 0x0003, 6);

    assert_eq!(read_eeprom_block(&mut cartridge), expected_block_bytes);
    assert_eq!(cartridge.read_eeprom_halfword(), Some(0x0000));

    cartridge.advance_cycles(GBA_EEPROM_SETTLE_CYCLES);
    assert_eq!(cartridge.read_eeprom_halfword(), Some(0x0001));
}

#[test]
fn eeprom_idle_status_reads_stay_busy_until_the_settle_window_elapses() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    write_eeprom_block(&mut cartridge, 0x0003, 6, [0xDE, 0xAD, 0xBE, 0xEF, 0x11, 0x22, 0x33, 0x44]);

    assert_eq!(cartridge.read_eeprom_halfword(), Some(0x0000));

    cartridge.advance_cycles(GBA_EEPROM_SETTLE_CYCLES - 1);
    assert_eq!(cartridge.read_eeprom_halfword(), Some(0x0000));

    cartridge.advance_cycles(1);
    assert_eq!(cartridge.read_eeprom_halfword(), Some(0x0001));
}

#[test]
fn reports_live_eeprom_state_during_write_busy_and_readback_sequences() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let idle_state = cartridge.eeprom_state().unwrap();
    assert_eq!(idle_state.command(), GbaCartridgeEepromCommandState::None);
    assert!(!idle_state.busy());
    assert_eq!(idle_state.storage_byte_count(), 0x0200);

    write_eeprom_block(&mut cartridge, 0x0003, 6, [0xDE, 0xAD, 0xBE, 0xEF, 0x11, 0x22, 0x33, 0x44]);

    let busy_state = cartridge.eeprom_state().unwrap();
    assert_eq!(busy_state.command(), GbaCartridgeEepromCommandState::None);
    assert!(busy_state.busy());
    assert_eq!(busy_state.settle_remaining_cycles(), GBA_EEPROM_SETTLE_CYCLES);
    assert_eq!(busy_state.write_bit_address(), 0x0000_0100);

    begin_eeprom_read(&mut cartridge, 0x0003, 6);

    let read_state = cartridge.eeprom_state().unwrap();
    assert_eq!(read_state.command(), GbaCartridgeEepromCommandState::Read);
    assert_eq!(read_state.read_bits_remaining(), 68);
    assert_eq!(read_state.read_bit_address(), 0x0000_00C0);
}

#[test]
fn auto_initializes_and_grows_eeprom_storage_when_high_blocks_are_accessed_without_a_rom_signature() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let expected_block_bytes = [0xCA, 0xFE, 0xBA, 0xBE, 0x55, 0xAA, 0x12, 0x34];

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    write_eeprom_block(&mut cartridge, 0x0040, 10, expected_block_bytes);
    begin_eeprom_read(&mut cartridge, 0x0040, 10);

    assert_eq!(read_eeprom_block(&mut cartridge), expected_block_bytes);
}

#[test]
fn owner_rom_like_high_block_eeprom_reads_report_the_expected_bit_address_and_grown_storage() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    let block_index = 0x0359;
    let address_bit_count = 10;
    let expected_block_bytes = [0xA5, 0x5A, 0xC3, 0x3C, 0x96, 0x69, 0xF0, 0x0F];
    rom_bytes[0x0100..0x0108].copy_from_slice(b"EEPROM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    write_eeprom_block(&mut cartridge, block_index, address_bit_count, expected_block_bytes);
    begin_eeprom_read(&mut cartridge, block_index, address_bit_count);

    let read_state = cartridge.eeprom_state().unwrap();
    assert_eq!(read_state.command(), GbaCartridgeEepromCommandState::Read);
    assert_eq!(read_state.read_bits_remaining(), 68);
    assert_eq!(read_state.read_bit_address(), 0x0000_D640);
    assert_eq!(read_state.storage_byte_count(), 0x2000);

    assert_eq!(read_eeprom_block(&mut cartridge), expected_block_bytes);
}

#[test]
fn infers_eeprom_save_storage_from_explicit_save_bytes_when_the_rom_has_no_signature() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let mut save_bytes = vec![0xFF; 0x0000_0200];
    save_bytes[0x0000..0x0008].copy_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF, 0x11, 0x22, 0x33, 0x44]);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge.load_save_bytes(&save_bytes).unwrap();
    begin_eeprom_read(&mut cartridge, 0x0000, 6);

    assert_eq!(read_eeprom_block(&mut cartridge), [0xDE, 0xAD, 0xBE, 0xEF, 0x11, 0x22, 0x33, 0x44]);
    assert_eq!(cartridge.save_bytes(), Some(save_bytes));
}

#[test]
fn rejects_save_bytes_before_any_rom_is_loaded() {
    let mut cartridge = GbaCartridge::new();

    let load_error = cartridge.load_save_bytes(&vec![0xFF; 0x0000_8000]).unwrap_err();

    assert_eq!(load_error.message(), "gba cartridge save bytes require cartridge ROM bytes to be loaded first");
}

#[test]
fn rejects_incompatible_save_byte_lengths_for_detected_save_devices() {
    let mut cartridge = GbaCartridge::new();
    let mut rom_bytes = build_test_rom(0x0020_0000);
    rom_bytes[0x0100..0x0106].copy_from_slice(b"SRAM_V");

    cartridge.load_rom_bytes(&rom_bytes).unwrap();

    let load_error = cartridge.load_save_bytes(&vec![0xFF; 0x0001_0000]).unwrap_err();

    assert_eq!(
        load_error.message(),
        "gba cartridge save data length 65536 bytes is incompatible with detected Sram save storage"
    );
}

#[test]
fn rejects_roms_that_do_not_reach_the_header() {
    let mut cartridge = GbaCartridge::new();

    let load_error = cartridge
        .load_rom_bytes(&vec![0x00; GBA_CARTRIDGE_HEADER_BYTE_COUNT - 1])
        .unwrap_err();

    assert_eq!(load_error.message(), "gba cartridge header requires at least 192 bytes but received 191");
}
