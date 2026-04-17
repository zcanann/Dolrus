use crate::GbaMachine;

use super::super::super::machine_e_reader_test_support::{
    configure_e_reader_led_scaled_game_pak_delay as configure_shared_e_reader_led_scaled_game_pak_delay, provision_e_reader_test_cartridge,
};

pub(super) const E_READER_LED_LOW_VALUE: u8 = 5;
pub(super) const E_READER_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 17;

pub(super) fn build_e_reader_game_pak_test_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    provision_e_reader_test_cartridge(&mut machine);
    machine
}

pub(super) fn configure_e_reader_led_scaled_game_pak_delay(
    machine: &mut GbaMachine,
    led_low_value: u8,
) {
    configure_shared_e_reader_led_scaled_game_pak_delay(machine, led_low_value);
}
