use emulation_common_bus::BusDevice;

use super::test_support::{
    advance_e_reader_scanline, assert_e_reader_data_words, build_e_reader_scan_card_bytes_from_blocks, build_e_reader_scanline_block, build_test_rom,
    read_e_reader_data_word, reset_e_reader, set_e_reader_scan_enabled, set_e_reader_scan_height,
};
use crate::{
    GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT, GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT, GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GbaCartridge,
    GbaCartridgeSaveType,
};

#[test]
fn rejects_e_reader_scan_card_queueing_without_a_provisioned_e_reader() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();

    let queue_error = cartridge
        .queue_e_reader_scan_card_bytes(&build_e_reader_scan_card_bytes_from_blocks(&[build_e_reader_scanline_block(0x1200)]))
        .unwrap_err();

    assert_eq!(
        queue_error.message(),
        "gba cartridge e-reader scan-card queueing requires a provisioned e-reader"
    );
}

#[test]
fn e_reader_scan_status_starts_idle_after_queueing_cards() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![build_e_reader_scanline_block(0x1200)])
        .unwrap();

    let scan_status = cartridge.e_reader_scan_status().unwrap();

    assert!(!scan_status.scan_enabled());
    assert_eq!(scan_status.scan_x(), 0);
    assert_eq!(scan_status.scan_y(), 0);
    assert_eq!(scan_status.configured_scan_height(), 0);
    assert!(!scan_status.current_scanline_block_loaded());
    assert_eq!(scan_status.activated_scan_card_count(), 0);
    assert_eq!(scan_status.queued_scan_card_count(), 1);
    assert_eq!(scan_status.active_scan_card_scanline_block_count(), 0);
    assert_eq!(scan_status.remaining_scanline_block_count(), 0);
}

#[test]
fn e_reader_scan_status_tracks_active_scan_progress() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![
            build_e_reader_scanline_block(0x1200),
            build_e_reader_scanline_block(0x3400),
        ])
        .unwrap();
    set_e_reader_scan_height(&mut cartridge, 2);

    set_e_reader_scan_enabled(&mut cartridge, true);
    let initial_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(initial_scan_status.scan_enabled());
    assert_eq!(initial_scan_status.scan_x(), 0);
    assert_eq!(initial_scan_status.scan_y(), 0);
    assert_eq!(initial_scan_status.configured_scan_height(), 2);
    assert!(initial_scan_status.current_scanline_block_loaded());
    assert_eq!(initial_scan_status.activated_scan_card_count(), 1);
    assert_eq!(initial_scan_status.queued_scan_card_count(), 0);
    assert_eq!(initial_scan_status.active_scan_card_scanline_block_count(), 2);
    assert_eq!(initial_scan_status.remaining_scanline_block_count(), 1);

    advance_e_reader_scanline(&mut cartridge);
    let advanced_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(advanced_scan_status.scan_enabled());
    assert_eq!(advanced_scan_status.scan_x(), 0);
    assert_eq!(advanced_scan_status.scan_y(), 1);
    assert_eq!(advanced_scan_status.configured_scan_height(), 2);
    assert!(advanced_scan_status.current_scanline_block_loaded());
    assert_eq!(advanced_scan_status.activated_scan_card_count(), 1);
    assert_eq!(advanced_scan_status.queued_scan_card_count(), 0);
    assert_eq!(advanced_scan_status.active_scan_card_scanline_block_count(), 2);
    assert_eq!(advanced_scan_status.remaining_scanline_block_count(), 0);

    set_e_reader_scan_enabled(&mut cartridge, false);
    let paused_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(!paused_scan_status.scan_enabled());
    assert_eq!(paused_scan_status.scan_x(), 0);
    assert_eq!(paused_scan_status.scan_y(), 1);
    assert_eq!(paused_scan_status.configured_scan_height(), 2);
    assert!(paused_scan_status.current_scanline_block_loaded());
    assert_eq!(paused_scan_status.activated_scan_card_count(), 1);
    assert_eq!(paused_scan_status.queued_scan_card_count(), 0);
    assert_eq!(paused_scan_status.active_scan_card_scanline_block_count(), 2);
    assert_eq!(paused_scan_status.remaining_scanline_block_count(), 0);
}

#[test]
fn e_reader_scan_control_reports_led_scaled_game_pak_irq_delay_cycles() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB2, 0x00)
        .unwrap();
    cartridge
        .write_u8(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB3, 0x30)
        .unwrap();

    let first_request = cartridge
        .write_u8_and_report_game_pak_interrupt(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0, 0x18)
        .unwrap();
    let second_request = cartridge
        .write_u8_and_report_game_pak_interrupt(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + 0x0000_FFB0, 0x18)
        .unwrap();

    assert!(!first_request.requested());
    assert!(second_request.requested());
    assert_eq!(second_request.additional_irq_entry_delay_cycles(), 0x4000);
}

#[test]
fn e_reader_scan_status_distinguishes_a_latched_last_scanline_block_from_exhausted_scan_data() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![build_e_reader_scanline_block(0x1200)])
        .unwrap();

    set_e_reader_scan_enabled(&mut cartridge, true);
    let active_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(active_scan_status.scan_enabled());
    assert!(active_scan_status.current_scanline_block_loaded());
    assert_eq!(active_scan_status.activated_scan_card_count(), 1);
    assert_eq!(active_scan_status.queued_scan_card_count(), 0);
    assert_eq!(active_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(cartridge.queued_e_reader_scan_card_count(), 0);
    assert_eq!(active_scan_status.remaining_scanline_block_count(), 0);

    advance_e_reader_scanline(&mut cartridge);
    let exhausted_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(exhausted_scan_status.scan_enabled());
    assert!(!exhausted_scan_status.current_scanline_block_loaded());
    assert_eq!(exhausted_scan_status.activated_scan_card_count(), 1);
    assert_eq!(exhausted_scan_status.queued_scan_card_count(), 0);
    assert_eq!(exhausted_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(exhausted_scan_status.remaining_scanline_block_count(), 0);
}

#[test]
fn e_reader_scan_status_reports_configured_scan_height_from_serial_registers() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();

    set_e_reader_scan_height(&mut cartridge, 0x0123);

    let scan_status = cartridge.e_reader_scan_status().unwrap();

    assert_eq!(scan_status.configured_scan_height(), 0x0123);
}

#[test]
fn e_reader_reset_register_preserves_active_scan_progress_metadata() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![
            build_e_reader_scanline_block(0x1200),
            build_e_reader_scanline_block(0x3400),
        ])
        .unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![build_e_reader_scanline_block(0x5600)])
        .unwrap();
    set_e_reader_scan_height(&mut cartridge, 2);

    set_e_reader_scan_enabled(&mut cartridge, true);
    advance_e_reader_scanline(&mut cartridge);
    advance_e_reader_scanline(&mut cartridge);

    let scan_status_before_reset = cartridge.e_reader_scan_status().unwrap();
    assert!(scan_status_before_reset.scan_enabled());
    assert_eq!(scan_status_before_reset.scan_x(), 210);
    assert_eq!(scan_status_before_reset.scan_y(), 0);
    assert_eq!(scan_status_before_reset.configured_scan_height(), 2);
    assert!(!scan_status_before_reset.current_scanline_block_loaded());
    assert_eq!(scan_status_before_reset.activated_scan_card_count(), 1);
    assert_eq!(scan_status_before_reset.queued_scan_card_count(), 1);
    assert_eq!(scan_status_before_reset.active_scan_card_scanline_block_count(), 2);
    assert_eq!(scan_status_before_reset.remaining_scanline_block_count(), 0);

    reset_e_reader(&mut cartridge);

    let scan_status_after_reset = cartridge.e_reader_scan_status().unwrap();
    assert!(!scan_status_after_reset.scan_enabled());
    assert_eq!(scan_status_after_reset.scan_x(), 210);
    assert_eq!(scan_status_after_reset.scan_y(), 0);
    assert_eq!(scan_status_after_reset.configured_scan_height(), 2);
    assert!(!scan_status_after_reset.current_scanline_block_loaded());
    assert_eq!(scan_status_after_reset.activated_scan_card_count(), 1);
    assert_eq!(scan_status_after_reset.queued_scan_card_count(), 1);
    assert_eq!(scan_status_after_reset.active_scan_card_scanline_block_count(), 2);
    assert_eq!(scan_status_after_reset.remaining_scanline_block_count(), 0);
    assert_eq!(read_e_reader_data_word(&cartridge, 0), 0x0000);
}

#[test]
fn restarting_e_reader_scan_after_reset_before_advancing_to_the_next_scan_column_restarts_the_active_card() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let first_card_block = build_e_reader_scanline_block(0x1200);
    let second_card_block = build_e_reader_scanline_block(0x5600);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![first_card_block])
        .unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![second_card_block])
        .unwrap();

    set_e_reader_scan_enabled(&mut cartridge, true);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));

    reset_e_reader(&mut cartridge);
    set_e_reader_scan_enabled(&mut cartridge, true);

    let restarted_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(restarted_scan_status.scan_enabled());
    assert_eq!(restarted_scan_status.scan_x(), 0);
    assert_eq!(restarted_scan_status.scan_y(), 0);
    assert!(restarted_scan_status.current_scanline_block_loaded());
    assert_eq!(restarted_scan_status.activated_scan_card_count(), 1);
    assert_eq!(restarted_scan_status.queued_scan_card_count(), 1);
    assert_eq!(restarted_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(restarted_scan_status.remaining_scanline_block_count(), 0);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));
}

#[test]
fn restarting_e_reader_scan_after_reset_after_advancing_to_the_next_scan_column_consumes_the_next_queued_scan_card() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let first_card_block = build_e_reader_scanline_block(0x1200);
    let second_card_block = build_e_reader_scanline_block(0x5600);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![first_card_block])
        .unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![second_card_block])
        .unwrap();
    set_e_reader_scan_height(&mut cartridge, 1);

    set_e_reader_scan_enabled(&mut cartridge, true);
    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &[0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT]);

    reset_e_reader(&mut cartridge);
    set_e_reader_scan_enabled(&mut cartridge, true);

    let restarted_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert!(restarted_scan_status.scan_enabled());
    assert_eq!(restarted_scan_status.scan_x(), 0);
    assert_eq!(restarted_scan_status.scan_y(), 0);
    assert!(restarted_scan_status.current_scanline_block_loaded());
    assert_eq!(restarted_scan_status.activated_scan_card_count(), 2);
    assert_eq!(restarted_scan_status.queued_scan_card_count(), 0);
    assert_eq!(restarted_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(restarted_scan_status.remaining_scanline_block_count(), 0);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x5600));
}

#[test]
fn queued_e_reader_scan_card_bytes_pack_little_endian_words_and_zero_pad_partial_blocks() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let mut scan_card_bytes = vec![0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 5];

    scan_card_bytes[0..2].copy_from_slice(&0x1234u16.to_le_bytes());
    scan_card_bytes[2..4].copy_from_slice(&0x5678u16.to_le_bytes());
    scan_card_bytes[GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT..GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 5]
        .copy_from_slice(&[0xBC, 0x9A, 0xF0, 0xDE, 0x55]);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card_bytes(&scan_card_bytes)
        .unwrap();

    set_e_reader_scan_enabled(&mut cartridge, true);
    assert_eq!(read_e_reader_data_word(&cartridge, 0), 0x1234);
    assert_eq!(read_e_reader_data_word(&cartridge, 1), 0x5678);
    assert_eq!(read_e_reader_data_word(&cartridge, 2), 0x0000);

    advance_e_reader_scanline(&mut cartridge);
    assert_eq!(read_e_reader_data_word(&cartridge, 0), 0x9ABC);
    assert_eq!(read_e_reader_data_word(&cartridge, 1), 0xDEF0);
    assert_eq!(read_e_reader_data_word(&cartridge, 2), 0x0055);
    assert_eq!(read_e_reader_data_word(&cartridge, 3), 0x0000);
}

#[test]
fn queued_e_reader_scan_cards_feed_scanline_blocks_in_order() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let first_block = build_e_reader_scanline_block(0x1200);
    let second_block = build_e_reader_scanline_block(0x3400);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![first_block, second_block])
        .unwrap();

    set_e_reader_scan_enabled(&mut cartridge, true);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));

    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x3400));

    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &[0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT]);
}

#[test]
fn restarting_e_reader_scan_before_advancing_to_the_next_scan_column_restarts_the_active_card() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let first_card_block = build_e_reader_scanline_block(0x1200);
    let second_card_block = build_e_reader_scanline_block(0x5600);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![first_card_block])
        .unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![second_card_block])
        .unwrap();

    set_e_reader_scan_enabled(&mut cartridge, true);
    let first_card_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(first_card_scan_status.activated_scan_card_count(), 1);
    assert_eq!(first_card_scan_status.queued_scan_card_count(), 1);
    assert_eq!(first_card_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));

    set_e_reader_scan_enabled(&mut cartridge, false);
    set_e_reader_scan_enabled(&mut cartridge, true);
    let restarted_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(restarted_scan_status.activated_scan_card_count(), 1);
    assert_eq!(restarted_scan_status.queued_scan_card_count(), 1);
    assert_eq!(restarted_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(restarted_scan_status.remaining_scanline_block_count(), 1);
    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));
}

#[test]
fn restarting_e_reader_scan_after_advancing_to_the_next_scan_column_consumes_the_next_queued_scan_card() {
    let mut cartridge = GbaCartridge::new();
    let rom_bytes = build_test_rom(0x0020_0000);
    let first_card_block = build_e_reader_scanline_block(0x1200);
    let second_card_block = build_e_reader_scanline_block(0x5600);

    cartridge.load_rom_bytes(&rom_bytes).unwrap();
    cartridge
        .provision_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    cartridge.provision_e_reader(true).unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![first_card_block])
        .unwrap();
    cartridge
        .queue_e_reader_scan_card(vec![second_card_block])
        .unwrap();
    set_e_reader_scan_height(&mut cartridge, 1);

    set_e_reader_scan_enabled(&mut cartridge, true);
    let first_card_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(first_card_scan_status.activated_scan_card_count(), 1);
    assert_eq!(first_card_scan_status.queued_scan_card_count(), 1);
    assert_eq!(first_card_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(first_card_scan_status.scan_x(), 0);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x1200));

    advance_e_reader_scanline(&mut cartridge);
    let advanced_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(advanced_scan_status.scan_x(), 210);
    assert_eq!(advanced_scan_status.scan_y(), 0);
    assert_eq!(advanced_scan_status.activated_scan_card_count(), 1);
    assert_eq!(advanced_scan_status.queued_scan_card_count(), 1);
    assert_eq!(advanced_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_e_reader_data_words(&cartridge, &[0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT]);

    set_e_reader_scan_enabled(&mut cartridge, false);
    set_e_reader_scan_enabled(&mut cartridge, true);
    let second_card_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(second_card_scan_status.activated_scan_card_count(), 2);
    assert_eq!(second_card_scan_status.queued_scan_card_count(), 0);
    assert_eq!(second_card_scan_status.active_scan_card_scanline_block_count(), 1);
    assert_eq!(second_card_scan_status.scan_x(), 0);
    assert_eq!(second_card_scan_status.remaining_scanline_block_count(), 1);
    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x5600));

    set_e_reader_scan_enabled(&mut cartridge, false);
    set_e_reader_scan_enabled(&mut cartridge, true);
    let empty_restart_scan_status = cartridge.e_reader_scan_status().unwrap();
    assert_eq!(empty_restart_scan_status.activated_scan_card_count(), 0);
    assert_eq!(empty_restart_scan_status.queued_scan_card_count(), 0);
    assert_eq!(empty_restart_scan_status.active_scan_card_scanline_block_count(), 0);
    assert_eq!(empty_restart_scan_status.remaining_scanline_block_count(), 0);
    assert_e_reader_data_words(&cartridge, &build_e_reader_scanline_block(0x5600));

    advance_e_reader_scanline(&mut cartridge);
    assert_e_reader_data_words(&cartridge, &[0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_WORD_COUNT]);
}
