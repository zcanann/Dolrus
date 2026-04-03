use crate::GbaMachine;
use emulation_gba_interrupts::GbaInterruptKind;

use super::machine_interrupt_game_pak_request_irq_delay_test_support::clear_interrupt_request;

pub(super) fn request_game_pak_irq_through_host_scan_enable(machine: &mut GbaMachine) {
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
}

pub(super) fn prepare_host_scanline_advance_request(machine: &mut GbaMachine) {
    machine.set_cartridge_e_reader_scan_enabled(true).unwrap();
    clear_interrupt_request(machine, GbaInterruptKind::GamePak);
}

pub(super) fn request_game_pak_irq_through_host_scanline_advance(machine: &mut GbaMachine) {
    machine.advance_cartridge_e_reader_scanline().unwrap();
}
