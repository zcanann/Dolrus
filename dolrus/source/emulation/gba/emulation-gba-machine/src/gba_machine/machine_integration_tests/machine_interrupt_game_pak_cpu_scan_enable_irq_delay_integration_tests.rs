use super::machine_interrupt_game_pak_cpu_request_irq_delay_test_support::{
    CPU_LED_LOW_VALUE, CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES, build_cpu_game_pak_test_machine, configure_led_scaled_game_pak_delay,
    request_game_pak_irq_through_cpu_scan_enable,
};
use super::machine_interrupt_game_pak_scan_enable_irq_delay_test_support::{
    ScanEnableGamePakIrqDelayTestHarness, assert_scan_enable_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled,
    assert_scan_enable_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled,
    assert_scan_enable_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_reenabled,
    assert_scan_enable_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_reenabled,
    assert_scan_enable_request_preserves_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt,
    assert_scan_enable_request_preserves_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt,
    assert_scan_enable_request_preserves_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active,
    assert_scan_enable_request_rearms_pending_irq_delivery_without_waiting_for_a_machine_step,
    assert_scan_enable_request_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown,
    assert_scan_enable_request_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown,
    assert_scan_enable_request_uses_led_register_to_extend_a_newly_armed_game_pak_irq_delay,
};

const CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS: ScanEnableGamePakIrqDelayTestHarness = ScanEnableGamePakIrqDelayTestHarness {
    build_game_pak_test_machine: build_cpu_game_pak_test_machine,
    configure_game_pak_irq_delay: configure_led_scaled_game_pak_delay,
    request_game_pak_irq: request_game_pak_irq_through_cpu_scan_enable,
    default_led_low_value: CPU_LED_LOW_VALUE,
    default_expected_led_scaled_irq_delay_cycles: CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
};

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    assert_scan_enable_request_rearms_pending_irq_delivery_without_waiting_for_a_machine_step(CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS);
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_use_the_led_register_to_extend_a_newly_armed_game_pak_irq_delay() {
    assert_scan_enable_request_uses_led_register_to_extend_a_newly_armed_game_pak_irq_delay(
        CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
        CPU_LED_LOW_VALUE,
        CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

#[test]
fn cpu_game_pak_stores_preserve_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    assert_scan_enable_request_preserves_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt(
        CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_game_pak_stores_preserve_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt() {
    assert_scan_enable_request_preserves_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt(
        CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_game_pak_stores_preserve_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active() {
    assert_scan_enable_request_preserves_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active(
        CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled() {
    assert_scan_enable_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled(
        CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled() {
    assert_scan_enable_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled(
        CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_game_pak_irq_delay_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown() {
    assert_scan_enable_request_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown(
        CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_game_pak_irq_delay_discards_a_latched_led_extension_if_if_is_cleared_before_ie_is_reenabled() {
    assert_scan_enable_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_reenabled(
        CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_game_pak_irq_delay_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown() {
    assert_scan_enable_request_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown(
        CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_game_pak_irq_delay_discards_a_latched_led_extension_if_if_is_cleared_before_ime_is_reenabled() {
    assert_scan_enable_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_reenabled(
        CPU_SCAN_ENABLE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}
