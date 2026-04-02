use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::super::super::machine_test_support::GBA_IO_START_ADDRESS;
use super::machine_interrupt_game_pak_test_support::{
    GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, provision_e_reader_test_cartridge,
};

pub(super) const CPU_LED_LOW_VALUE: u8 = 5;
pub(super) const CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 17;

pub(super) fn build_cpu_game_pak_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
}

pub(super) fn configure_led_scaled_game_pak_delay(
    machine: &mut GbaMachine,
    led_low_value: u8,
) {
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, u32::from(led_low_value)))
        .unwrap();
}

pub(super) fn request_game_pak_irq_through_cpu_scan_enable(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)?;
            memory.store(GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
        })
        .unwrap();
}

pub(super) fn prepare_cpu_scanline_advance_request(machine: &mut GbaMachine) {
    request_game_pak_irq_through_cpu_scan_enable(machine);
    clear_interrupt_request(machine, GbaInterruptKind::GamePak);
}

pub(super) fn request_game_pak_irq_through_cpu_scanline_advance(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, 0))
        .unwrap();
}

pub(super) fn clear_interrupt_request(
    machine: &mut GbaMachine,
    interrupt_kind: GbaInterruptKind,
) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(interrupt_kind.bit_mask()),
            )
        })
        .unwrap();
}

pub(super) fn write_interrupt_enable_mask(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(enabled_interrupt_mask),
            )
        })
        .unwrap();
}

pub(super) fn write_master_interrupt_enable(
    machine: &mut GbaMachine,
    master_interrupt_enable: u16,
) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(master_interrupt_enable),
            )
        })
        .unwrap();
}

pub(super) fn configure_active_timer0_irq(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), enabled_interrupt_mask)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
}
