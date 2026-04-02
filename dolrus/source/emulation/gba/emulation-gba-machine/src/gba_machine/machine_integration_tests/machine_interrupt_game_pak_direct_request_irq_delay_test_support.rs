use crate::GbaMachine;

pub(super) use super::machine_interrupt_game_pak_request_irq_delay_test_support::{
    clear_interrupt_request, write_interrupt_enable_mask, write_master_interrupt_enable,
};

pub(super) const DIRECT_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES: u32 = 10;
pub(super) const DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES: u32 = 17;

pub(super) fn build_direct_game_pak_test_machine() -> GbaMachine {
    GbaMachine::new().unwrap()
}

pub(super) fn request_game_pak_interrupt_with_additional_delay(machine: &mut GbaMachine) {
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(DIRECT_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();
}

pub(super) fn request_game_pak_interrupt_without_additional_delay(machine: &mut GbaMachine) {
    machine.request_game_pak_interrupt().unwrap();
}
