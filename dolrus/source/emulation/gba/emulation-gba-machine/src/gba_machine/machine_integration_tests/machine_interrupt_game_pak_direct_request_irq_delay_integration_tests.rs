use emulation_gba_interrupts::GbaInterruptKind;

use super::machine_interrupt_game_pak_direct_request_irq_delay_test_support::{
    build_direct_game_pak_test_machine, build_direct_single_request_game_pak_irq_delay_test_harness,
};
use super::machine_interrupt_game_pak_request_irq_delay_test_support::{write_interrupt_enable_mask, write_master_interrupt_enable};
use super::machine_interrupt_game_pak_single_request_irq_delay_test_support::{
    assert_single_request_discards_a_deferred_configured_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled,
    assert_single_request_discards_a_deferred_configured_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled,
    assert_single_request_discards_a_latched_configured_game_pak_irq_delay_if_if_is_cleared_before_ie_is_reenabled,
    assert_single_request_discards_a_latched_configured_game_pak_irq_delay_if_if_is_cleared_before_ime_is_reenabled,
    assert_single_request_preserves_a_configured_game_pak_irq_delay_until_ie_enables_the_pending_interrupt,
    assert_single_request_preserves_a_configured_game_pak_irq_delay_until_ime_enables_the_pending_interrupt,
    assert_single_request_preserves_the_default_configured_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active,
    assert_single_request_restarts_with_the_configured_extension_after_ie_is_disabled_and_reenabled_mid_countdown,
    assert_single_request_restarts_with_the_configured_extension_after_ime_is_disabled_and_reenabled_mid_countdown,
    assert_single_request_uses_the_default_configured_game_pak_irq_delay_to_extend_a_newly_armed_irq_delay,
};

#[test]
fn direct_game_pak_interrupt_requests_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.request_game_pak_interrupt().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_extend_a_newly_armed_irq_delivery_delay_without_waiting_for_a_machine_step() {
    assert_single_request_uses_the_default_configured_game_pak_irq_delay_to_extend_a_newly_armed_irq_delay(
        build_direct_single_request_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_preserve_the_extension_until_ie_enables_the_pending_interrupt() {
    assert_single_request_preserves_a_configured_game_pak_irq_delay_until_ie_enables_the_pending_interrupt(
        build_direct_single_request_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_preserve_the_extension_until_ime_enables_the_pending_interrupt() {
    assert_single_request_preserves_a_configured_game_pak_irq_delay_until_ime_enables_the_pending_interrupt(
        build_direct_single_request_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_discard_the_extension_if_if_is_cleared_before_ie_is_enabled() {
    assert_single_request_discards_a_deferred_configured_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled(
        build_direct_single_request_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_discard_the_extension_if_if_is_cleared_before_ime_is_enabled() {
    assert_single_request_discards_a_deferred_configured_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled(
        build_direct_single_request_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_game_pak_irq_delay_restarts_with_the_direct_extension_after_ie_is_disabled_and_reenabled_mid_countdown() {
    assert_single_request_restarts_with_the_configured_extension_after_ie_is_disabled_and_reenabled_mid_countdown(
        build_direct_single_request_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_game_pak_irq_delay_discards_the_direct_extension_if_if_is_cleared_before_ie_is_reenabled() {
    assert_single_request_discards_a_latched_configured_game_pak_irq_delay_if_if_is_cleared_before_ie_is_reenabled(
        build_direct_single_request_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_game_pak_irq_delay_restarts_with_the_direct_extension_after_ime_is_disabled_and_reenabled_mid_countdown() {
    assert_single_request_restarts_with_the_configured_extension_after_ime_is_disabled_and_reenabled_mid_countdown(
        build_direct_single_request_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_game_pak_irq_delay_discards_the_direct_extension_if_if_is_cleared_before_ime_is_reenabled() {
    assert_single_request_discards_a_latched_configured_game_pak_irq_delay_if_if_is_cleared_before_ime_is_reenabled(
        build_direct_single_request_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_preserve_the_extension_while_a_timer_irq_countdown_is_already_active() {
    assert_single_request_preserves_the_default_configured_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active(
        build_direct_single_request_game_pak_irq_delay_test_harness(),
    );
}
