use crate::GbaMachine;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_interrupts::GbaInterruptKind;

pub(super) use super::machine_interrupt_game_pak_request_irq_delay_test_support::{
    clear_interrupt_request, write_interrupt_enable_mask, write_master_interrupt_enable,
};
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
