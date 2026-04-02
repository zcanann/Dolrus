use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::super::super::machine_test_support::GBA_IO_START_ADDRESS;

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
