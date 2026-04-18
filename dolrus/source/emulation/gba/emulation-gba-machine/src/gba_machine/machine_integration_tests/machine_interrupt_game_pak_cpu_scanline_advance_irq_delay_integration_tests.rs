use super::machine_interrupt_game_pak_cpu_request_irq_delay_test_support::{
    prepare_cpu_scanline_advance_request, request_game_pak_irq_through_cpu_scanline_advance,
};
use super::machine_interrupt_game_pak_ereader_irq_delay_test_support::{
    E_READER_LED_LOW_VALUE, E_READER_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES, build_e_reader_game_pak_test_machine, configure_e_reader_led_scaled_game_pak_delay,
};
use super::machine_interrupt_game_pak_request_irq_delay_test_support::{clear_interrupt_request, write_interrupt_enable_mask};
use super::machine_interrupt_game_pak_single_request_irq_delay_test_support::{
    SingleRequestGamePakIrqDelayTestHarness, assert_single_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled,
    assert_single_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled,
    assert_single_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_reenabled,
    assert_single_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_reenabled,
    assert_single_request_preserves_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt,
    assert_single_request_preserves_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt,
    assert_single_request_preserves_the_default_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active,
    assert_single_request_rearms_pending_irq_delivery_without_waiting_for_a_machine_step,
    assert_single_request_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown,
    assert_single_request_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown,
    assert_single_request_uses_the_default_led_register_to_extend_a_newly_armed_game_pak_irq_delay,
};
use super::machine_interrupt_game_pak_vblank_vcounter_irq_delay_test_support::{
    VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK, VBLANK_VCOUNTER_INTERRUPT_MASK,
    assert_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared,
    assert_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming,
};

const TEST_PROGRAM_ADDRESS: u32 = 0x0200_06A0;

const CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS: SingleRequestGamePakIrqDelayTestHarness = SingleRequestGamePakIrqDelayTestHarness {
    build_game_pak_test_machine: build_e_reader_game_pak_test_machine,
    configure_game_pak_irq_delay: Some(configure_e_reader_led_scaled_game_pak_delay),
    prepare_game_pak_request: Some(prepare_cpu_scanline_advance_request),
    request_game_pak_irq: request_game_pak_irq_through_cpu_scanline_advance,
    default_game_pak_delay_configuration_value: Some(E_READER_LED_LOW_VALUE),
    default_expected_game_pak_irq_delay_cycles: E_READER_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
};

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    assert_single_request_rearms_pending_irq_delivery_without_waiting_for_a_machine_step(CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS);
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_use_the_led_register_to_extend_a_newly_armed_game_pak_irq_delay() {
    assert_single_request_uses_the_default_led_register_to_extend_a_newly_armed_game_pak_irq_delay(CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS);
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_preserve_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    assert_single_request_preserves_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt(
        CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_preserve_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt() {
    assert_single_request_preserves_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt(
        CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled() {
    assert_single_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled(
        CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled() {
    assert_single_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled(
        CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_scanline_advance_game_pak_irq_delay_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown() {
    assert_single_request_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown(
        CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_scanline_advance_game_pak_irq_delay_discards_a_latched_led_extension_if_if_is_cleared_before_ie_is_reenabled() {
    assert_single_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_reenabled(
        CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_scanline_advance_game_pak_irq_delay_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown() {
    assert_single_request_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown(
        CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_scanline_advance_game_pak_irq_delay_discards_a_latched_led_extension_if_if_is_cleared_before_ime_is_reenabled() {
    assert_single_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_reenabled(
        CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_e_reader_scanline_advance_preserves_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active() {
    assert_single_request_preserves_the_default_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active(
        CPU_SCANLINE_ADVANCE_GAME_PAK_IRQ_DELAY_TEST_HARNESS,
    );
}

#[test]
fn cpu_scanline_advance_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming() {
    assert_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming(
        build_e_reader_game_pak_test_machine,
        prepare_cpu_scanline_advance_request,
        Some(configure_e_reader_led_scaled_game_pak_delay),
        request_game_pak_irq_through_cpu_scanline_advance,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_INTERRUPT_MASK,
        Some(VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK),
        Some(E_READER_LED_LOW_VALUE),
        E_READER_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

#[test]
fn cpu_scanline_advance_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared() {
    assert_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared(
        build_e_reader_game_pak_test_machine,
        prepare_cpu_scanline_advance_request,
        Some(configure_e_reader_led_scaled_game_pak_delay),
        request_game_pak_irq_through_cpu_scanline_advance,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_INTERRUPT_MASK,
        Some(VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK),
        Some(E_READER_LED_LOW_VALUE),
        E_READER_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
        TEST_PROGRAM_ADDRESS,
    );
}
