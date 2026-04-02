use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::super::super::machine_test_support::GBA_IO_START_ADDRESS;

pub(super) const DIRECT_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES: u32 = 10;
pub(super) const DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES: u32 = 17;

pub(super) fn build_direct_game_pak_test_machine() -> GbaMachine {
    GbaMachine::new().unwrap()
}

pub(super) fn configure_direct_game_pak_irq_delay(
    _machine: &mut GbaMachine,
    _led_low_value: u8,
) {
}

pub(super) fn request_game_pak_interrupt_with_additional_delay(machine: &mut GbaMachine) {
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(DIRECT_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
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
