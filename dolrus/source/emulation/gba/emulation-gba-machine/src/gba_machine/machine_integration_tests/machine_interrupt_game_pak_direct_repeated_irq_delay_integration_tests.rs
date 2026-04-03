use super::machine_interrupt_game_pak_direct_request_irq_delay_test_support::{
    DIRECT_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES, DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES, build_direct_game_pak_test_machine,
    request_game_pak_interrupt_with_additional_delay, request_game_pak_interrupt_without_additional_delay,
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
    build_direct_repeated_game_pak_irq_delay_test_harness,
};

const DIRECT_MID_COUNTDOWN_GAME_PAK_IRQ_DELAY_CYCLES: u32 = DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES - DIRECT_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES;

fn direct_repeated_game_pak_irq_delay_test_harness() -> super::machine_interrupt_game_pak_repeated_irq_delay_test_support::RepeatedGamePakIrqDelayTestHarness {
    build_direct_repeated_game_pak_irq_delay_test_harness(
        build_direct_game_pak_test_machine,
        DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
        DIRECT_MID_COUNTDOWN_GAME_PAK_IRQ_DELAY_CYCLES,
        request_game_pak_interrupt_with_additional_delay,
        request_game_pak_interrupt_with_additional_delay,
        request_game_pak_interrupt_without_additional_delay,
    )
}

#[test]
fn direct_repeated_game_pak_requests_do_not_restart_an_active_irq_delay_with_additional_cycles() {
    assert_repeated_game_pak_requests_do_not_restart_an_active_irq_delay(direct_repeated_game_pak_irq_delay_test_harness());
}

#[test]
fn direct_repeated_game_pak_requests_do_not_replace_a_deferred_irq_delay_with_additional_cycles() {
    assert_repeated_game_pak_requests_do_not_replace_a_deferred_irq_delay(direct_repeated_game_pak_irq_delay_test_harness());
}

#[test]
fn direct_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ie_enables_the_pending_interrupt() {
    assert_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ie_enables_the_pending_interrupt(
        direct_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ime_enables_the_pending_interrupt() {
    assert_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ime_enables_the_pending_interrupt(
        direct_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_repeated_game_pak_requests_discard_the_first_deferred_irq_delay_if_if_is_cleared_before_ie_is_enabled() {
    assert_repeated_game_pak_requests_discard_the_first_deferred_irq_delay_if_if_is_cleared_before_ie_is_enabled(
        direct_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_repeated_game_pak_requests_discard_the_first_deferred_irq_delay_if_if_is_cleared_before_ime_is_enabled() {
    assert_repeated_game_pak_requests_discard_the_first_deferred_irq_delay_if_if_is_cleared_before_ime_is_enabled(
        direct_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_repeated_game_pak_requests_preserve_the_latched_direct_extension_after_ie_is_disabled_mid_countdown() {
    assert_repeated_game_pak_requests_preserve_the_first_latched_irq_delay_after_ie_is_disabled_mid_countdown(direct_repeated_game_pak_irq_delay_test_harness());
}

#[test]
fn direct_repeated_game_pak_requests_preserve_the_latched_direct_extension_after_ime_is_disabled_mid_countdown() {
    assert_repeated_game_pak_requests_preserve_the_first_latched_irq_delay_after_ime_is_disabled_mid_countdown(
        direct_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_repeated_game_pak_requests_discard_the_first_latched_direct_extension_if_if_is_cleared_before_ie_is_reenabled() {
    assert_repeated_game_pak_requests_discard_the_first_latched_irq_delay_if_if_is_cleared_before_ie_is_reenabled(
        direct_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_repeated_game_pak_requests_discard_the_first_latched_direct_extension_if_if_is_cleared_before_ime_is_reenabled() {
    assert_repeated_game_pak_requests_discard_the_first_latched_irq_delay_if_if_is_cleared_before_ime_is_reenabled(
        direct_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_repeated_game_pak_requests_replace_a_discarded_latched_direct_extension_with_a_fresh_request_before_ie_is_reenabled() {
    assert_repeated_game_pak_requests_replace_a_discarded_latched_irq_delay_with_a_fresh_request_before_ie_is_reenabled(
        direct_repeated_game_pak_irq_delay_test_harness(),
    );
}

#[test]
fn direct_repeated_game_pak_requests_replace_a_discarded_latched_direct_extension_with_a_fresh_request_before_ime_is_reenabled() {
    assert_repeated_game_pak_requests_replace_a_discarded_latched_irq_delay_with_a_fresh_request_before_ime_is_reenabled(
        direct_repeated_game_pak_irq_delay_test_harness(),
    );
}
