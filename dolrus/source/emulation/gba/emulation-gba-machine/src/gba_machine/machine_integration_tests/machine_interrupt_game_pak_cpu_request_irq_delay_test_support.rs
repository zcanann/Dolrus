use crate::GbaMachine;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_interrupts::GbaInterruptKind;

use super::super::super::machine_e_reader_test_support::{GBA_GAME_PAK_EREADER_CONTROL0_ADDRESS, GBA_GAME_PAK_EREADER_CONTROL1_ADDRESS};
use super::machine_interrupt_game_pak_request_irq_delay_test_support::clear_interrupt_request;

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
