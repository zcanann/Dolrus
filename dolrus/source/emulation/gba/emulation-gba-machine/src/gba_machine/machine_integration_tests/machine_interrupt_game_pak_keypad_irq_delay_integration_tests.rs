use emulation_gba_input::GbaKey;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::machine_interrupt_game_pak_cpu_competing_irq_delay_test_support::{
    assert_cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared,
    assert_cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared,
    assert_cpu_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared,
    assert_cpu_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time,
};
use super::machine_interrupt_game_pak_host_competing_irq_delay_test_support::{
    assert_host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared,
    assert_host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared,
    assert_host_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared,
    assert_host_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time,
};

fn configure_active_keypad_irq(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), enabled_interrupt_mask)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();

    assert_eq!(
        machine
            .write_key_control(0x4000 | GbaKey::A.bit_mask())
            .unwrap(),
        0x4001
    );
    assert!(machine.press_key(GbaKey::A).unwrap());
}

#[test]
fn host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_keypad_request_is_cleared() {
    assert_host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
        GbaInterruptKind::Keypad,
        configure_active_keypad_irq,
    );
}

#[test]
fn host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_keypad_request_is_cleared() {
    assert_host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
        GbaInterruptKind::Keypad,
        configure_active_keypad_irq,
    );
}

#[test]
fn host_game_pak_irq_delay_survives_keypad_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    assert_host_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(GbaInterruptKind::Keypad, configure_active_keypad_irq);
}

#[test]
fn host_game_pak_irq_delay_survives_keypad_irq_service_until_the_keypad_request_is_cleared() {
    assert_host_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(GbaInterruptKind::Keypad, configure_active_keypad_irq);
}

#[test]
fn cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_keypad_request_is_cleared() {
    assert_cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
        GbaInterruptKind::Keypad,
        configure_active_keypad_irq,
    );
}

#[test]
fn cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_keypad_request_is_cleared() {
    assert_cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
        GbaInterruptKind::Keypad,
        configure_active_keypad_irq,
    );
}

#[test]
fn cpu_game_pak_irq_delay_survives_keypad_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    assert_cpu_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(GbaInterruptKind::Keypad, configure_active_keypad_irq);
}

#[test]
fn cpu_game_pak_irq_delay_survives_keypad_irq_service_until_the_keypad_request_is_cleared() {
    assert_cpu_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(GbaInterruptKind::Keypad, configure_active_keypad_irq);
}
