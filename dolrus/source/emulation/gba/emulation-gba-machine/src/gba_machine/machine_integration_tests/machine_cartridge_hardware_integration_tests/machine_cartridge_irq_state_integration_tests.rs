use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_cartridge::GbaCartridgeSaveType;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use super::super::machine_test_support::build_test_cartridge_rom_with_fill_and_entry_branch;
use crate::GbaMachine;

#[test]
fn reloading_a_cartridge_clears_machine_owned_game_pak_irq_state() {
    let initial_rom = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E);
    let replacement_rom = build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0xFF, 0xEA00_0000);
    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&initial_rom).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(4)
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(11));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(4));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine.load_cartridge_rom_bytes(&replacement_rom).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn disabling_e_reader_clears_machine_owned_game_pak_irq_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine.provision_cartridge_e_reader(false).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap_or_default();
    assert!(!cartridge_hardware_state.provisioned_e_reader());
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn resetting_e_reader_clears_machine_owned_game_pak_irq_state_without_dropping_hardware_state_visibility() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine.reset_cartridge_e_reader().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(!cartridge_hardware_state.e_reader_scan_enabled());
    assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 14);
    assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
}

#[test]
fn loading_e_reader_backed_save_bytes_clears_machine_owned_game_pak_irq_state_without_dropping_live_scan_visibility() {
    let mut machine = GbaMachine::new().unwrap();
    let replacement_cartridge_save_bytes = vec![0xFF; 0x0002_0000];
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine
        .load_cartridge_save_bytes(&replacement_cartridge_save_bytes)
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(cartridge_hardware_state.e_reader_scan_enabled());
    assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 14);
    assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
    assert!(cartridge_hardware_state.e_reader_current_scanline_block_loaded());
}

#[test]
fn disabling_e_reader_scan_clears_machine_owned_game_pak_irq_state_without_dropping_scan_progress_visibility() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(false).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(!cartridge_hardware_state.e_reader_scan_enabled());
    assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 14);
    assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
}

#[test]
fn changing_e_reader_scan_height_clears_machine_owned_game_pak_irq_state_without_dropping_visible_e_reader_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine.set_cartridge_e_reader_scan_height(28).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(!cartridge_hardware_state.e_reader_scan_enabled());
    assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 28);
    assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 0);
    assert!(cartridge_hardware_state.e_reader_current_scanline_block_loaded());
}

#[test]
fn queueing_e_reader_scan_card_bytes_clears_machine_owned_game_pak_irq_state_without_dropping_live_scan_visibility() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x12, 0x34, 0x56])
        .unwrap();
    machine.set_cartridge_e_reader_scan_height(14).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(),
                GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    machine
        .queue_cartridge_e_reader_scan_card_bytes(&[0x78, 0x9A, 0xBC])
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();

    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());
    assert!(cartridge_hardware_state.e_reader_scan_enabled());
    assert_eq!(cartridge_hardware_state.e_reader_configured_scan_height(), 14);
    assert_eq!(cartridge_hardware_state.e_reader_activated_scan_card_count(), 1);
    assert_eq!(cartridge_hardware_state.e_reader_queued_scan_card_count(), 1);
    assert!(cartridge_hardware_state.e_reader_current_scanline_block_loaded());
}

#[test]
fn reprovisioning_save_type_away_from_flash1m_clears_machine_owned_game_pak_irq_state() {
    let mut machine = GbaMachine::new().unwrap();
    machine
        .load_cartridge_rom_bytes(&build_test_cartridge_rom_with_fill_and_entry_branch(0x0002_0000, 0x00, 0xEA00_002E))
        .unwrap();
    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .memory_map
        .store(0x0E00_FFB2, Arm7tdmiMemoryAccessWidth::Byte, 5)
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, Some(10));
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap();
    assert!(cartridge_hardware_state.provisioned_e_reader());

    machine
        .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Sram))
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.active_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    assert_eq!(machine.cartridge_provisioned_save_type().unwrap(), Some(GbaCartridgeSaveType::Sram));
    let cartridge_hardware_state = machine.cartridge_hardware_state().unwrap().unwrap_or_default();
    assert!(!cartridge_hardware_state.provisioned_e_reader());
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request() & GbaInterruptKind::GamePak.bit_mask(), 0);
            Ok(())
        })
        .unwrap();
}
