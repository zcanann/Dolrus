use crate::GbaMachine;

use super::machine_interrupt_game_pak_single_request_irq_delay_test_support::SingleRequestGamePakIrqDelayTestHarness;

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

pub(super) fn build_direct_single_request_game_pak_irq_delay_test_harness() -> SingleRequestGamePakIrqDelayTestHarness {
    SingleRequestGamePakIrqDelayTestHarness {
        build_game_pak_test_machine: build_direct_game_pak_test_machine,
        configure_game_pak_irq_delay: None,
        prepare_game_pak_request: None,
        request_game_pak_irq: request_game_pak_interrupt_with_additional_delay,
        default_game_pak_delay_configuration_value: None,
        default_expected_game_pak_irq_delay_cycles: DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    }
}
