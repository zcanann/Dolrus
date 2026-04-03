use emulation_gba_interrupts::GbaInterruptKind;

use super::machine_interrupt_game_pak_competing_irq_delay_test_support::{
    DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
    assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_after_irq_service_but_before_the_active_request_is_cleared,
    assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_before_the_active_request_is_cleared,
    assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_game_pak_becomes_enabled_after_the_active_request_is_cleared,
    assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_ime_is_restored_after_the_active_request_is_cleared,
    assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared,
    assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared,
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_game_pak_becomes_enabled_after_the_active_request_is_cleared,
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_ime_is_restored,
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_the_active_request_is_cleared,
    assert_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared,
    assert_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time,
};
use super::machine_interrupt_game_pak_ppu_irq_delay_test_support::configure_active_vcounter_irq;

#[test]
fn direct_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_vcounter_request_is_cleared() {
    assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_vcounter_request_is_cleared() {
    assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_is_discarded_when_the_stale_game_pak_request_is_cleared_before_game_pak_becomes_enabled_once_the_active_vcounter_request_is_cleared()
 {
    assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_game_pak_becomes_enabled_after_the_active_request_is_cleared(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_is_discarded_when_the_stale_game_pak_request_is_cleared_before_ime_is_restored_once_the_active_vcounter_request_is_cleared() {
    assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_ime_is_restored_after_the_active_request_is_cleared(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_game_pak_request_is_cleared_but_before_the_active_vcounter_request_is_cleared() {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_the_active_request_is_cleared(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_game_pak_request_is_cleared_but_before_game_pak_becomes_enabled_once_the_active_vcounter_request_is_cleared()
 {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_game_pak_becomes_enabled_after_the_active_request_is_cleared(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_game_pak_request_is_cleared_but_before_ime_is_restored_once_the_active_vcounter_request_is_cleared()
 {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_ime_is_restored(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_survives_vcounter_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    assert_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_survives_vcounter_irq_service_until_the_vcounter_request_is_cleared() {
    assert_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_before_the_active_vcounter_request_is_cleared() {
    assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_before_the_active_request_is_cleared(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_after_vcounter_irq_service_but_before_the_vcounter_request_is_cleared() {
    assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_after_irq_service_but_before_the_active_request_is_cleared(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        GbaInterruptKind::VCounter,
        configure_active_vcounter_irq,
    );
}
