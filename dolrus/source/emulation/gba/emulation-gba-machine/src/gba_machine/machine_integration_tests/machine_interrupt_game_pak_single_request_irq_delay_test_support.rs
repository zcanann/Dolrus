use emulation_gba_interrupts::GbaInterruptKind;

use crate::GbaMachine;

use super::machine_interrupt_game_pak_active_irq_test_support::configure_active_timer0_irq;
use super::machine_interrupt_game_pak_request_irq_delay_test_support::{clear_interrupt_request, write_interrupt_enable_mask, write_master_interrupt_enable};

type BuildGamePakTestMachine = fn() -> GbaMachine;
type ConfigureGamePakIrqDelay = fn(&mut GbaMachine, u8);
type PrepareGamePakIrqRequest = fn(&mut GbaMachine);
type RequestGamePakIrq = fn(&mut GbaMachine);

const BASE_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 7;
const ACTIVE_TIMER0_IRQ_DELAY_REMAINING_CYCLES: u32 = 3;

#[derive(Clone, Copy)]
pub(super) struct SingleRequestGamePakIrqDelayTestHarness {
    pub(super) build_game_pak_test_machine: BuildGamePakTestMachine,
    pub(super) configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    pub(super) prepare_game_pak_request: Option<PrepareGamePakIrqRequest>,
    pub(super) request_game_pak_irq: RequestGamePakIrq,
    pub(super) default_game_pak_delay_configuration_value: Option<u8>,
    pub(super) default_expected_game_pak_irq_delay_cycles: u32,
}

pub(super) fn assert_single_request_rearms_pending_irq_delivery_without_waiting_for_a_machine_step(test_harness: SingleRequestGamePakIrqDelayTestHarness) {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, GbaInterruptKind::GamePak.bit_mask(), 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    (test_harness.request_game_pak_irq)(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(BASE_GAME_PAK_IRQ_DELAY_CYCLES));
    assert_game_pak_interrupt_state(&machine, None, None);
}

fn assert_single_request_uses_a_configured_game_pak_irq_delay_to_extend_a_newly_armed_irq_delay(
    test_harness: SingleRequestGamePakIrqDelayTestHarness,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, GbaInterruptKind::GamePak.bit_mask(), 1);
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    (test_harness.request_game_pak_irq)(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
    assert_game_pak_interrupt_state(&machine, None, None);
}

pub(super) fn assert_single_request_uses_the_default_led_register_to_extend_a_newly_armed_game_pak_irq_delay(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_uses_a_configured_game_pak_irq_delay_to_extend_a_newly_armed_irq_delay(
        test_harness,
        test_harness.default_game_pak_delay_configuration_value,
        test_harness.default_expected_game_pak_irq_delay_cycles,
    );
}

pub(super) fn assert_single_request_uses_the_default_configured_game_pak_irq_delay_to_extend_a_newly_armed_irq_delay(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_uses_a_configured_game_pak_irq_delay_to_extend_a_newly_armed_irq_delay(
        test_harness,
        test_harness.default_game_pak_delay_configuration_value,
        test_harness.default_expected_game_pak_irq_delay_cycles,
    );
}

pub(super) fn assert_single_request_preserves_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, 0, 1);
    configure_default_game_pak_irq_delay_if_needed(test_harness, &mut machine);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    (test_harness.request_game_pak_irq)(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, Some(0), None);

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.default_expected_game_pak_irq_delay_cycles)
    );
}

pub(super) fn assert_single_request_preserves_a_configured_game_pak_irq_delay_until_ie_enables_the_pending_interrupt(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_preserves_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt(test_harness);
}

pub(super) fn assert_single_request_preserves_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, GbaInterruptKind::GamePak.bit_mask(), 0);
    configure_default_game_pak_irq_delay_if_needed(test_harness, &mut machine);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    (test_harness.request_game_pak_irq)(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, None, Some(0));

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.default_expected_game_pak_irq_delay_cycles)
    );
}

pub(super) fn assert_single_request_preserves_a_configured_game_pak_irq_delay_until_ime_enables_the_pending_interrupt(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_preserves_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt(test_harness);
}

pub(super) fn assert_single_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, 0, 1);
    configure_default_game_pak_irq_delay_if_needed(test_harness, &mut machine);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    (test_harness.request_game_pak_irq)(&mut machine);
    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

pub(super) fn assert_single_request_discards_a_deferred_configured_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled(test_harness);
}

pub(super) fn assert_single_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, GbaInterruptKind::GamePak.bit_mask(), 0);
    configure_default_game_pak_irq_delay_if_needed(test_harness, &mut machine);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    (test_harness.request_game_pak_irq)(&mut machine);
    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

pub(super) fn assert_single_request_discards_a_deferred_configured_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_discards_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled(test_harness);
}

pub(super) fn assert_single_request_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, GbaInterruptKind::GamePak.bit_mask(), 1);
    configure_default_game_pak_irq_delay_if_needed(test_harness, &mut machine);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    (test_harness.request_game_pak_irq)(&mut machine);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.default_expected_game_pak_irq_delay_cycles)
    );

    write_interrupt_enable_mask(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, Some(0), None);

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.default_expected_game_pak_irq_delay_cycles)
    );
}

pub(super) fn assert_single_request_restarts_with_the_configured_extension_after_ie_is_disabled_and_reenabled_mid_countdown(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown(test_harness);
}

pub(super) fn assert_single_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_reenabled(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, GbaInterruptKind::GamePak.bit_mask(), 1);
    configure_default_game_pak_irq_delay_if_needed(test_harness, &mut machine);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    (test_harness.request_game_pak_irq)(&mut machine);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.default_expected_game_pak_irq_delay_cycles)
    );

    write_interrupt_enable_mask(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, Some(0), None);

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

pub(super) fn assert_single_request_discards_a_latched_configured_game_pak_irq_delay_if_if_is_cleared_before_ie_is_reenabled(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_reenabled(test_harness);
}

pub(super) fn assert_single_request_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, GbaInterruptKind::GamePak.bit_mask(), 1);
    configure_default_game_pak_irq_delay_if_needed(test_harness, &mut machine);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    (test_harness.request_game_pak_irq)(&mut machine);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.default_expected_game_pak_irq_delay_cycles)
    );

    write_master_interrupt_enable(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, None, Some(0));

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.default_expected_game_pak_irq_delay_cycles)
    );
}

pub(super) fn assert_single_request_restarts_with_the_configured_extension_after_ime_is_disabled_and_reenabled_mid_countdown(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown(test_harness);
}

pub(super) fn assert_single_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_reenabled(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, GbaInterruptKind::GamePak.bit_mask(), 1);
    configure_default_game_pak_irq_delay_if_needed(test_harness, &mut machine);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    (test_harness.request_game_pak_irq)(&mut machine);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.default_expected_game_pak_irq_delay_cycles)
    );

    write_master_interrupt_enable(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, None, Some(0));

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

pub(super) fn assert_single_request_discards_a_latched_configured_game_pak_irq_delay_if_if_is_cleared_before_ime_is_reenabled(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_discards_a_latched_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_reenabled(test_harness);
}

fn assert_single_request_preserves_a_configured_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active(
    test_harness: SingleRequestGamePakIrqDelayTestHarness,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    let mut machine = (test_harness.build_game_pak_test_machine)();
    if let Some(prepare_game_pak_request) = test_harness.prepare_game_pak_request {
        prepare_game_pak_request(&mut machine);
    }
    configure_active_timer0_irq(&mut machine, GbaInterruptKind::Timer0.bit_mask());
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_TIMER0_IRQ_DELAY_REMAINING_CYCLES);

    (test_harness.request_game_pak_irq)(&mut machine);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(ACTIVE_TIMER0_IRQ_DELAY_REMAINING_CYCLES)
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.interrupt_enable(), GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::Timer0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
}

pub(super) fn assert_single_request_preserves_the_default_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_preserves_a_configured_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active(
        test_harness,
        test_harness.default_game_pak_delay_configuration_value,
        test_harness.default_expected_game_pak_irq_delay_cycles,
    );
}

pub(super) fn assert_single_request_preserves_the_default_configured_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active(
    test_harness: SingleRequestGamePakIrqDelayTestHarness
) {
    assert_single_request_preserves_a_configured_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active(
        test_harness,
        test_harness.default_game_pak_delay_configuration_value,
        test_harness.default_expected_game_pak_irq_delay_cycles,
    );
}

fn build_game_pak_test_machine_with_interrupt_configuration(
    test_harness: SingleRequestGamePakIrqDelayTestHarness,
    enabled_interrupt_mask: u16,
    master_interrupt_enable: u16,
) -> GbaMachine {
    let mut machine = (test_harness.build_game_pak_test_machine)();
    write_interrupt_enable_mask(&mut machine, enabled_interrupt_mask);
    write_master_interrupt_enable(&mut machine, master_interrupt_enable);
    if let Some(prepare_game_pak_request) = test_harness.prepare_game_pak_request {
        prepare_game_pak_request(&mut machine);
    }
    machine
}

fn configure_default_game_pak_irq_delay_if_needed(
    test_harness: SingleRequestGamePakIrqDelayTestHarness,
    machine: &mut GbaMachine,
) {
    configure_game_pak_irq_delay_if_needed(test_harness, machine, test_harness.default_game_pak_delay_configuration_value);
}

fn configure_game_pak_irq_delay_if_needed(
    test_harness: SingleRequestGamePakIrqDelayTestHarness,
    machine: &mut GbaMachine,
    game_pak_delay_configuration_value: Option<u8>,
) {
    if let (Some(configure_game_pak_irq_delay), Some(configuration_value)) = (test_harness.configure_game_pak_irq_delay, game_pak_delay_configuration_value) {
        configure_game_pak_irq_delay(machine, configuration_value);
    }
}

fn assert_game_pak_interrupt_state(
    machine: &GbaMachine,
    expected_interrupt_enable: Option<u16>,
    expected_master_interrupt_enable: Option<u16>,
) {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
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
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}
