use super::machine_interrupt_game_pak_ereader_irq_delay_test_support::{build_e_reader_game_pak_test_machine, configure_e_reader_led_scaled_game_pak_delay};
use super::machine_interrupt_game_pak_host_request_irq_delay_test_support::{
    request_game_pak_irq_through_host_scan_enable, request_game_pak_irq_through_host_scanline_advance,
};
use super::machine_interrupt_game_pak_repeated_irq_delay_test_support::{
    assert_repeated_game_pak_requests_discard_the_first_deferred_irq_delay_if_if_is_cleared_before_ie_is_enabled,
    assert_repeated_game_pak_requests_discard_the_first_deferred_irq_delay_if_if_is_cleared_before_ime_is_enabled,
    assert_repeated_game_pak_requests_discard_the_first_latched_irq_delay_if_if_is_cleared_before_ie_is_reenabled,
    assert_repeated_game_pak_requests_discard_the_first_latched_irq_delay_if_if_is_cleared_before_ime_is_reenabled,
    assert_repeated_game_pak_requests_do_not_replace_a_deferred_irq_delay, assert_repeated_game_pak_requests_do_not_restart_an_active_irq_delay,
    assert_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ie_enables_the_pending_interrupt,
    assert_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ime_enables_the_pending_interrupt,
    assert_repeated_game_pak_requests_preserve_the_first_latched_irq_delay_after_ie_is_disabled_mid_countdown,
    assert_repeated_game_pak_requests_preserve_the_first_latched_irq_delay_after_ime_is_disabled_mid_countdown,
    assert_repeated_game_pak_requests_replace_a_discarded_latched_irq_delay_with_a_fresh_request_before_ie_is_reenabled,
    assert_repeated_game_pak_requests_replace_a_discarded_latched_irq_delay_with_a_fresh_request_before_ime_is_reenabled,
    build_led_scaled_repeated_game_pak_irq_delay_test_harness,
};

fn host_repeated_game_pak_irq_delay_test_harness() -> super::machine_interrupt_game_pak_repeated_irq_delay_test_support::RepeatedGamePakIrqDelayTestHarness {
    build_led_scaled_repeated_game_pak_irq_delay_test_harness(
        build_e_reader_game_pak_test_machine,
        configure_e_reader_led_scaled_game_pak_delay,
        request_game_pak_irq_through_host_scan_enable,
        request_game_pak_irq_through_host_scanline_advance,
        request_game_pak_irq_through_host_scanline_advance,
    )
}

#[test]
fn host_repeated_game_pak_requests_do_not_restart_an_active_led_scaled_irq_delay() {
    assert_repeated_game_pak_requests_do_not_restart_an_active_irq_delay(host_repeated_game_pak_irq_delay_test_harness());
}

#[test]
fn host_repeated_game_pak_requests_do_not_replace_a_deferred_led_scaled_irq_delay() {
    assert_repeated_game_pak_requests_do_not_replace_a_deferred_irq_delay(host_repeated_game_pak_irq_delay_test_harness());
}

#[test]
fn host_repeated_game_pak_requests_preserve_the_first_deferred_led_scaled_irq_delay_until_ie_enables_the_pending_interrupt() {
    assert_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ie_enables_the_pending_interrupt(
        host_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn host_repeated_game_pak_requests_preserve_the_first_deferred_led_scaled_irq_delay_until_ime_enables_the_pending_interrupt() {
    assert_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ime_enables_the_pending_interrupt(
        host_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn host_repeated_game_pak_requests_discard_the_first_deferred_led_scaled_irq_delay_if_if_is_cleared_before_ie_is_enabled() {
    assert_repeated_game_pak_requests_discard_the_first_deferred_irq_delay_if_if_is_cleared_before_ie_is_enabled(
        host_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn host_repeated_game_pak_requests_discard_the_first_deferred_led_scaled_irq_delay_if_if_is_cleared_before_ime_is_enabled() {
    assert_repeated_game_pak_requests_discard_the_first_deferred_irq_delay_if_if_is_cleared_before_ime_is_enabled(
        host_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn host_repeated_game_pak_requests_preserve_the_first_latched_led_scaled_irq_delay_after_ie_is_disabled_mid_countdown() {
    assert_repeated_game_pak_requests_preserve_the_first_latched_irq_delay_after_ie_is_disabled_mid_countdown(host_repeated_game_pak_irq_delay_test_harness());
}

#[test]
fn host_repeated_game_pak_requests_preserve_the_first_latched_led_scaled_irq_delay_after_ime_is_disabled_mid_countdown() {
    assert_repeated_game_pak_requests_preserve_the_first_latched_irq_delay_after_ime_is_disabled_mid_countdown(host_repeated_game_pak_irq_delay_test_harness());
}

#[test]
fn host_repeated_game_pak_requests_discard_the_first_latched_led_scaled_irq_delay_if_if_is_cleared_before_ie_is_reenabled() {
    assert_repeated_game_pak_requests_discard_the_first_latched_irq_delay_if_if_is_cleared_before_ie_is_reenabled(
        host_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn host_repeated_game_pak_requests_discard_the_first_latched_led_scaled_irq_delay_if_if_is_cleared_before_ime_is_reenabled() {
    assert_repeated_game_pak_requests_discard_the_first_latched_irq_delay_if_if_is_cleared_before_ime_is_reenabled(
        host_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn host_repeated_game_pak_requests_replace_a_discarded_latched_led_scaled_irq_delay_with_a_fresh_request_before_ie_is_reenabled() {
    assert_repeated_game_pak_requests_replace_a_discarded_latched_irq_delay_with_a_fresh_request_before_ie_is_reenabled(
        host_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn host_repeated_game_pak_requests_replace_a_discarded_latched_led_scaled_irq_delay_with_a_fresh_request_before_ime_is_reenabled() {
    assert_repeated_game_pak_requests_replace_a_discarded_latched_irq_delay_with_a_fresh_request_before_ime_is_reenabled(
        host_repeated_game_pak_irq_delay_test_harness(),
    );
}
