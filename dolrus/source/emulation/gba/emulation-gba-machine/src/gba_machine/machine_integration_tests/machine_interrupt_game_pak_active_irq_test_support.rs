use emulation_gba_input::GbaKey;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

pub(super) fn configure_active_dma0_irq(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    configure_active_requested_irq(machine, enabled_interrupt_mask, GbaInterruptKind::Dma0);
}

pub(super) fn configure_active_keypad_irq(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), enabled_interrupt_mask)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();

    assert_eq!(
        machine
            .write_key_control(0x4000 | GbaKey::A.bit_mask())
            .unwrap(),
        0x4001
    );
    assert!(machine.press_key(GbaKey::A).unwrap());
}

pub(super) fn configure_active_serial_irq(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    configure_active_requested_irq(machine, enabled_interrupt_mask, GbaInterruptKind::Serial);
}

pub(super) fn configure_active_timer0_irq(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    configure_active_requested_irq(machine, enabled_interrupt_mask, GbaInterruptKind::Timer0);
}

fn configure_active_requested_irq(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
    interrupt_kind: GbaInterruptKind,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), enabled_interrupt_mask)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(interrupt_kind.bit_mask());
            Ok(())
        })
        .unwrap();
}
