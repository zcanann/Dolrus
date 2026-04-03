use crate::GbaMachine;

pub(super) use super::machine_interrupt_game_pak_request_irq_delay_test_support::{
    clear_interrupt_request, write_interrupt_enable_mask, write_master_interrupt_enable,
};
use super::machine_interrupt_game_pak_single_request_irq_delay_test_support::SingleRequestGamePakIrqDelayTestHarness;

pub(super) const DIRECT_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES: u32 = 10;
pub(super) const DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES: u32 = 17;
const DIRECT_GAME_PAK_UNUSED_DELAY_CONFIGURATION_VALUE: u8 = 0;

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
        configure_game_pak_irq_delay: ignore_direct_game_pak_irq_delay_configuration,
        prepare_game_pak_request: None,
        request_game_pak_irq: request_game_pak_interrupt_with_additional_delay,
        default_led_low_value: DIRECT_GAME_PAK_UNUSED_DELAY_CONFIGURATION_VALUE,
        default_expected_led_scaled_irq_delay_cycles: DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    }
}

fn ignore_direct_game_pak_irq_delay_configuration(
    _machine: &mut GbaMachine,
    _unused_delay_configuration_value: u8,
) {
}
