use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;

use crate::GbaMachine;

use super::machine_interrupt_game_pak_test_support::{GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, provision_e_reader_test_cartridge};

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
    machine
        .with_arm7tdmi_memory(|memory| memory.store(GBA_GAME_PAK_EREADER_LED_LOW_ADDRESS, Arm7tdmiMemoryAccessWidth::Byte, u32::from(led_low_value)))
        .unwrap();
}
