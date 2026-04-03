use crate::GbaMachine;

use super::machine_interrupt_game_pak_direct_request_irq_delay_test_support::{
    DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES, request_game_pak_interrupt_with_additional_delay,
};
use super::machine_interrupt_game_pak_request_irq_delay_test_support::{clear_interrupt_request, write_interrupt_enable_mask, write_master_interrupt_enable};
use super::machine_interrupt_game_pak_vblank_vcounter_irq_delay_test_support::{
    VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK, VBLANK_VCOUNTER_INTERRUPT_MASK,
    assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_after_simultaneous_ppu_irq_service_but_before_either_request_is_cleared_without_request_preparation,
    assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_before_either_competing_ppu_request_is_cleared_without_request_preparation,
    assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared_without_request_preparation,
    assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared_without_request_preparation,
    assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared_without_request_preparation,
    assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_once_both_competing_ppu_requests_are_cleared_without_request_preparation,
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_either_competing_ppu_request_is_cleared_without_request_preparation,
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared_without_request_preparation,
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared_without_request_preparation,
    assert_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared_without_request_preparation,
    assert_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming_without_request_preparation,
};

const TEST_PROGRAM_ADDRESS: u32 = 0x0200_0800;

fn build_direct_game_pak_test_machine() -> GbaMachine {
    GbaMachine::new().unwrap()
}

#[test]
fn direct_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming() {
    assert_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming_without_request_preparation(
        build_direct_game_pak_test_machine,
        None,
        request_game_pak_interrupt_with_additional_delay,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_INTERRUPT_MASK,
        Some(VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK),
        None,
        DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    );
}

#[test]
fn direct_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared() {
    assert_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared_without_request_preparation(
        build_direct_game_pak_test_machine,
        None,
        request_game_pak_interrupt_with_additional_delay,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK,
        None,
        None,
        DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
        TEST_PROGRAM_ADDRESS,
    );
}

#[test]
fn direct_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_before_either_competing_ppu_request_is_cleared() {
    assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_before_either_competing_ppu_request_is_cleared_without_request_preparation(
        build_direct_game_pak_test_machine,
        None,
        request_game_pak_interrupt_with_additional_delay,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_INTERRUPT_MASK,
        Some(VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK),
        None,
    );
}

#[test]
fn direct_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_after_simultaneous_ppu_irq_service_but_before_either_request_is_cleared() {
    assert_game_pak_irq_delay_is_discarded_when_the_game_pak_request_is_cleared_after_simultaneous_ppu_irq_service_but_before_either_request_is_cleared_without_request_preparation(
        build_direct_game_pak_test_machine,
        None,
        request_game_pak_interrupt_with_additional_delay,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK,
        None,
        None,
        TEST_PROGRAM_ADDRESS,
    );
}

#[test]
fn direct_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_game_pak_request_is_cleared_but_before_either_competing_ppu_request_is_cleared() {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_either_competing_ppu_request_is_cleared_without_request_preparation(
        build_direct_game_pak_test_machine,
        None,
        request_game_pak_interrupt_with_additional_delay,
        request_game_pak_interrupt_with_additional_delay,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_INTERRUPT_MASK,
        Some(VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK),
        None,
        DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    );
}

#[test]
fn direct_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared() {
    assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
        build_direct_game_pak_test_machine,
        None,
        request_game_pak_interrupt_with_additional_delay,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_INTERRUPT_MASK,
        VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK,
        None,
        DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    );
}

#[test]
fn direct_game_pak_irq_delay_is_discarded_when_the_stale_game_pak_request_is_cleared_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared()
 {
    assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
        build_direct_game_pak_test_machine,
        None,
        request_game_pak_interrupt_with_additional_delay,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_INTERRUPT_MASK,
        VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK,
        None,
    );
}

#[test]
fn direct_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_game_pak_request_is_cleared_but_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared()
 {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_game_pak_becomes_enabled_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
        build_direct_game_pak_test_machine,
        None,
        request_game_pak_interrupt_with_additional_delay,
        request_game_pak_interrupt_with_additional_delay,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_INTERRUPT_MASK,
        VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK,
        None,
        DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    );
}

#[test]
fn direct_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_once_both_competing_ppu_requests_are_cleared() {
    assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
        build_direct_game_pak_test_machine,
        None,
        request_game_pak_interrupt_with_additional_delay,
        clear_interrupt_request,
        write_master_interrupt_enable,
        VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK,
        None,
        DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    );
}

#[test]
fn direct_game_pak_irq_delay_is_discarded_when_the_stale_game_pak_request_is_cleared_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared() {
    assert_game_pak_irq_delay_is_discarded_when_the_stale_request_is_cleared_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
        build_direct_game_pak_test_machine,
        None,
        request_game_pak_interrupt_with_additional_delay,
        clear_interrupt_request,
        write_master_interrupt_enable,
        VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK,
        None,
    );
}

#[test]
fn direct_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_game_pak_request_is_cleared_but_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared()
 {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_ime_is_restored_once_both_competing_ppu_requests_are_cleared_without_request_preparation(
        build_direct_game_pak_test_machine,
        None,
        request_game_pak_interrupt_with_additional_delay,
        request_game_pak_interrupt_with_additional_delay,
        clear_interrupt_request,
        write_master_interrupt_enable,
        VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK,
        None,
        DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    );
}
