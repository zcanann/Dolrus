use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::machine_interrupt_game_pak_cpu_competing_irq_delay_test_support::{
    assert_cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay,
    assert_cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay,
    assert_cpu_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay,
    assert_cpu_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay,
};
use super::machine_interrupt_game_pak_host_competing_irq_delay_test_support::{
    assert_host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared,
    assert_host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared,
    assert_host_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared,
    assert_host_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time,
};

const CPU_LED_LOW_VALUE: u8 = 5;
const CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 17;

fn configure_active_serial_irq(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), enabled_interrupt_mask)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Serial.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_serial_countdown_source_is_cleared() {
    assert_host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
        GbaInterruptKind::Serial,
        configure_active_serial_irq,
    );
}

#[test]
fn host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_serial_countdown_source_is_cleared() {
    assert_host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
        GbaInterruptKind::Serial,
        configure_active_serial_irq,
    );
}

#[test]
fn host_game_pak_irq_delay_survives_serial_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    assert_host_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(GbaInterruptKind::Serial, configure_active_serial_irq);
}

#[test]
fn host_game_pak_irq_delay_survives_serial_irq_service_until_the_serial_request_is_cleared() {
    assert_host_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(GbaInterruptKind::Serial, configure_active_serial_irq);
}

#[test]
fn cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_serial_countdown_source_is_cleared() {
    assert_cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay(
        GbaInterruptKind::Serial,
        configure_active_serial_irq,
        CPU_LED_LOW_VALUE,
        CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

#[test]
fn cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_serial_countdown_source_is_cleared() {
    assert_cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay(
        GbaInterruptKind::Serial,
        configure_active_serial_irq,
        CPU_LED_LOW_VALUE,
        CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

#[test]
fn cpu_game_pak_irq_delay_survives_serial_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    assert_cpu_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay(
        GbaInterruptKind::Serial,
        configure_active_serial_irq,
        CPU_LED_LOW_VALUE,
        CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

#[test]
fn cpu_game_pak_irq_delay_survives_serial_irq_service_until_the_serial_request_is_cleared() {
    assert_cpu_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay(
        GbaInterruptKind::Serial,
        configure_active_serial_irq,
        CPU_LED_LOW_VALUE,
        CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}
