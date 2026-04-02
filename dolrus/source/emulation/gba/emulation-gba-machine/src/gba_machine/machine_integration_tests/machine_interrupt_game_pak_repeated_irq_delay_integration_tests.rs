use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::super::super::machine_test_support::GBA_IO_START_ADDRESS;
use super::machine_interrupt_game_pak_test_support::{
    GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, provision_e_reader_test_cartridge,
};

#[test]
fn host_repeated_game_pak_requests_do_not_restart_an_active_led_scaled_irq_delay() {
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
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 9))
        .unwrap();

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
fn cpu_repeated_game_pak_requests_do_not_restart_an_active_led_scaled_irq_delay() {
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

    enable_e_reader_scan_through_cpu(&mut machine);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 9))
        .unwrap();

    advance_e_reader_scanline_through_cpu(&mut machine);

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
fn host_repeated_game_pak_requests_do_not_replace_a_deferred_led_scaled_irq_delay() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_timer_and_game_pak_interrupts(&mut machine);
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 4))
        .unwrap();

    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 9))
        .unwrap();

    machine.advance_cartridge_e_reader_scanline().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    clear_timer0_interrupt_request(&mut machine);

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
fn cpu_repeated_game_pak_requests_do_not_replace_a_deferred_led_scaled_irq_delay() {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    configure_active_timer_and_game_pak_interrupts(&mut machine);
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 4))
        .unwrap();

    enable_e_reader_scan_through_cpu(&mut machine);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 9))
        .unwrap();

    advance_e_reader_scanline_through_cpu(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    clear_timer0_interrupt_request(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

fn configure_active_timer_and_game_pak_interrupts(machine: &mut GbaMachine) {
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
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);
}

fn enable_e_reader_scan_through_cpu(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();
}

fn advance_e_reader_scanline_through_cpu(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0))
        .unwrap();
}

fn clear_timer0_interrupt_request(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(GbaInterruptKind::Timer0.bit_mask()),
            )
        })
        .unwrap();
}
