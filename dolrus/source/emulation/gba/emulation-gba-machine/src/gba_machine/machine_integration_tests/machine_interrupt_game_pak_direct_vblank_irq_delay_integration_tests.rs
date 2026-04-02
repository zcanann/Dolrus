use emulation_gba_interrupts::GbaInterruptKind;

use super::machine_interrupt_game_pak_competing_irq_delay_test_support::{
    assert_direct_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared,
    assert_direct_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared,
    assert_direct_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared,
    assert_direct_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time,
};
use super::machine_interrupt_game_pak_ppu_irq_delay_test_support::configure_active_vblank_irq;

#[test]
fn direct_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_vblank_request_is_cleared() {
    assert_direct_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
        GbaInterruptKind::VBlank,
        configure_active_vblank_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_vblank_request_is_cleared() {
    assert_direct_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
        GbaInterruptKind::VBlank,
        configure_active_vblank_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_survives_vblank_irq_service_when_game_pak_is_already_enabled_at_request_time() {
    assert_direct_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(
        GbaInterruptKind::VBlank,
        configure_active_vblank_irq,
    );
}

#[test]
fn direct_game_pak_irq_delay_survives_vblank_irq_service_until_the_vblank_request_is_cleared() {
    assert_direct_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(GbaInterruptKind::VBlank, configure_active_vblank_irq);
}
