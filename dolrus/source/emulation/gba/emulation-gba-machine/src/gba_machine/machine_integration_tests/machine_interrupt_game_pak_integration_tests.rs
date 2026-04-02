use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmPrivilegeMode;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use super::super::super::GbaMachine;
use super::super::machine_test_support::{GBA_IO_START_ADDRESS, initialize_arm7tdmi_instruction_execution, write_word};

const GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS: u32 = 0x0E00_FFB0;
const GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS: u32 = 0x0E00_FFB1;
const GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS: u32 = 0x0E00_FFB2;

fn provision_e_reader_test_cartridge(machine: &mut GbaMachine) {
    machine
        .load_cartridge_rom_bytes(&build_test_e_reader_cartridge_rom())
        .unwrap();
    machine.provision_cartridge_e_reader(true).unwrap();
}

fn build_test_e_reader_cartridge_rom() -> Vec<u8> {
    let mut rom_bytes = vec![0xFF; 0x0002_0000];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"E-READER\0\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"PSAE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_test_cartridge_header_checksum(&rom_bytes);
    rom_bytes[0x0100..0x0109].copy_from_slice(b"FLASH1M_V");

    rom_bytes
}

fn compute_test_cartridge_header_checksum(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, byte_value| running_sum.wrapping_add(*byte_value));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}

fn step_until_irq_is_serviced(machine: &mut GbaMachine) {
    for _step_index in 0..16 {
        machine.step(1).unwrap();
        if machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap()
            == ArmPrivilegeMode::Irq
        {
            return;
        }
    }

    panic!("expected the machine to service the pending IRQ within the bounded step budget");
}

#[test]
fn enabling_e_reader_scan_requests_a_game_pak_irq_through_the_cartridge_seam_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn advancing_an_e_reader_scanline_requests_a_game_pak_irq_through_the_cartridge_seam_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.advance_cartridge_e_reader_scanline().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_e_reader_scanline_advance_uses_the_led_register_to_extend_a_newly_armed_game_pak_irq_delay() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 4))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.advance_cartridge_e_reader_scanline().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_e_reader_scanline_advance_preserves_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.advance_cartridge_e_reader_scanline().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn host_e_reader_scanline_advance_preserves_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.advance_cartridge_e_reader_scanline().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn host_e_reader_scanline_advance_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.advance_cartridge_e_reader_scanline().unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_e_reader_scanline_advance_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.advance_cartridge_e_reader_scanline().unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_e_reader_scanline_advance_preserves_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.advance_cartridge_e_reader_scanline().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.interrupt_enable(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_e_reader_scan_enable_uses_the_led_register_to_extend_a_newly_armed_game_pak_irq_delay() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 4))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_e_reader_scan_enable_preserves_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn host_e_reader_scan_enable_preserves_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn host_e_reader_scan_enable_preserves_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.interrupt_enable(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_timer_countdown_source_is_cleared() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_timer_countdown_source_is_cleared() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_serial_countdown_source_is_cleared() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_serial_countdown_source_is_cleared() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_game_pak_irq_delay_survives_timer_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    let program_instruction_address = 0x0200_0508;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_game_pak_irq_delay_survives_timer_irq_service_until_the_timer_request_is_cleared() {
    let program_instruction_address = 0x0200_0500;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_game_pak_irq_delay_survives_serial_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    let program_instruction_address = 0x0200_0518;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn host_game_pak_irq_delay_survives_serial_irq_service_until_the_serial_request_is_cleared() {
    let program_instruction_address = 0x0200_0510;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn clearing_if_before_enabling_ie_discards_a_deferred_led_scaled_game_pak_irq_delay() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn clearing_if_before_enabling_ime_discards_a_deferred_led_scaled_game_pak_irq_delay() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_game_pak_irq_delay_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn host_game_pak_irq_delay_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn cpu_game_pak_irq_delay_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn cpu_game_pak_irq_delay_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18))
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18))
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_preserve_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn cpu_game_pak_stores_preserve_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn cpu_game_pak_stores_preserve_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.interrupt_enable(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_timer_countdown_source_is_cleared() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_timer_countdown_source_is_cleared() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_serial_countdown_source_is_cleared() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_serial_countdown_source_is_cleared() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_irq_delay_survives_timer_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    let program_instruction_address = 0x0200_0608;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn cpu_game_pak_irq_delay_survives_timer_irq_service_until_the_timer_request_is_cleared() {
    let program_instruction_address = 0x0200_0600;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn cpu_game_pak_irq_delay_survives_serial_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    let program_instruction_address = 0x0200_0618;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn cpu_game_pak_irq_delay_survives_serial_irq_service_until_the_serial_request_is_cleared() {
    let program_instruction_address = 0x0200_0610;

    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    write_word(&mut machine, program_instruction_address, 0xE3A0_1001);
    write_word(&mut machine, program_instruction_address + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask() | GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Serial.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_use_the_led_register_to_extend_a_newly_armed_game_pak_irq_delay() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 6))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0))
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_preserve_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0))
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_preserve_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::GamePak.bit_mask()),
            )
        })
        .unwrap();
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 5))
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0))
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(17));
}
