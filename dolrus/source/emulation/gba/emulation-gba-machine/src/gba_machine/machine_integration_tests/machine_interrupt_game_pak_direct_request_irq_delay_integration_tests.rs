use emulation_gba_interrupts::GbaInterruptKind;

use crate::GbaMachine;

use super::machine_interrupt_game_pak_active_irq_test_support::configure_active_timer0_irq;
use super::machine_interrupt_game_pak_direct_request_irq_delay_test_support::{
    DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES, build_direct_game_pak_test_machine, clear_interrupt_request, request_game_pak_interrupt_with_additional_delay,
    write_interrupt_enable_mask, write_master_interrupt_enable,
};

const ACTIVE_TIMER0_IRQ_DELAY_REMAINING_CYCLES: u32 = 3;

#[test]
fn direct_game_pak_interrupt_requests_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    machine.request_game_pak_interrupt().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    assert_interrupt_state(&machine, GbaInterruptKind::GamePak.bit_mask(), None, None);
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_extend_a_newly_armed_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));
    assert_interrupt_state(&machine, GbaInterruptKind::GamePak.bit_mask(), None, None);
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_preserve_the_extension_until_ie_enables_the_pending_interrupt() {
    let mut machine = build_direct_game_pak_test_machine();
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_interrupt_state(&machine, GbaInterruptKind::GamePak.bit_mask(), Some(0), None);

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_preserve_the_extension_until_ime_enables_the_pending_interrupt() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_interrupt_state(&machine, GbaInterruptKind::GamePak.bit_mask(), None, Some(0));

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_discard_the_extension_if_if_is_cleared_before_ie_is_enabled() {
    let mut machine = build_direct_game_pak_test_machine();
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);
    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_discard_the_extension_if_if_is_cleared_before_ime_is_enabled() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);
    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

#[test]
fn direct_game_pak_irq_delay_restarts_with_the_direct_extension_after_ie_is_disabled_and_reenabled_mid_countdown() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));

    write_interrupt_enable_mask(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_interrupt_state(&machine, GbaInterruptKind::GamePak.bit_mask(), Some(0), None);

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));
}

#[test]
fn direct_game_pak_irq_delay_discards_the_direct_extension_if_if_is_cleared_before_ie_is_reenabled() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));

    write_interrupt_enable_mask(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_interrupt_state(&machine, GbaInterruptKind::GamePak.bit_mask(), Some(0), None);

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

#[test]
fn direct_game_pak_irq_delay_restarts_with_the_direct_extension_after_ime_is_disabled_and_reenabled_mid_countdown() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));

    write_master_interrupt_enable(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_interrupt_state(&machine, GbaInterruptKind::GamePak.bit_mask(), None, Some(0));

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));
}

#[test]
fn direct_game_pak_irq_delay_discards_the_direct_extension_if_if_is_cleared_before_ime_is_reenabled() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));

    write_master_interrupt_enable(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_interrupt_state(&machine, GbaInterruptKind::GamePak.bit_mask(), None, Some(0));

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

#[test]
fn direct_game_pak_interrupt_requests_with_additional_delay_preserve_the_extension_while_a_timer_irq_countdown_is_already_active() {
    let mut machine = build_direct_game_pak_test_machine();
    configure_active_timer0_irq(&mut machine, GbaInterruptKind::Timer0.bit_mask());
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_TIMER0_IRQ_DELAY_REMAINING_CYCLES);

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(ACTIVE_TIMER0_IRQ_DELAY_REMAINING_CYCLES)
    );
    assert_interrupt_state(
        &machine,
        GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
        Some(GbaInterruptKind::Timer0.bit_mask()),
        None,
    );

    clear_interrupt_request(&mut machine, GbaInterruptKind::Timer0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));
}

fn assert_interrupt_state(
    machine: &GbaMachine,
    expected_interrupt_request: u16,
    expected_interrupt_enable: Option<u16>,
    expected_master_interrupt_enable: Option<u16>,
) {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), expected_interrupt_request);
            if let Some(expected_interrupt_enable) = expected_interrupt_enable {
                assert_eq!(register_bank.interrupt_enable(), expected_interrupt_enable);
            }
            if let Some(expected_master_interrupt_enable) = expected_master_interrupt_enable {
                assert_eq!(register_bank.master_interrupt_enable(), expected_master_interrupt_enable);
            }
            Ok(())
        })
        .unwrap();
}

fn assert_no_interrupt_requests(machine: &GbaMachine) {
    assert_interrupt_state(machine, 0, None, None);
}
