use emulation_gba_interrupts::GbaInterruptKind;

use crate::GbaMachine;

use super::machine_interrupt_game_pak_active_irq_test_support::configure_active_timer0_irq;
use super::machine_interrupt_game_pak_request_irq_delay_test_support::{clear_interrupt_request, write_interrupt_enable_mask, write_master_interrupt_enable};

pub(super) type BuildGamePakTestMachine = fn() -> GbaMachine;
pub(super) type ConfigureGamePakIrqDelay = fn(&mut GbaMachine, u8);
pub(super) type RequestGamePakIrq = fn(&mut GbaMachine);

const ACTIVE_IRQ_DELAY_REMAINING_CYCLES: u32 = 5;
const DEFERRED_IRQ_DELAY_REMAINING_CYCLES: u32 = 3;
const ACTIVE_TIMER0_IRQ_DELAY_REMAINING_CYCLES: u32 = 2;
pub(super) const REPEATED_REQUEST_INITIAL_LED_LOW_VALUE: u8 = 4;
pub(super) const REPEATED_REQUEST_RETRY_LED_LOW_VALUE: u8 = 9;
pub(super) const REPEATED_REQUEST_EXPECTED_LED_SCALED_DELAY_CYCLES: u32 = 15;
pub(super) const REPEATED_REQUEST_RETRY_LED_SCALED_DELAY_CYCLES: u32 = 25;

#[derive(Clone, Copy)]
pub(super) struct RepeatedGamePakIrqDelayTestHarness {
    pub(super) build_game_pak_test_machine: BuildGamePakTestMachine,
    pub(super) configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    pub(super) initial_game_pak_delay_configuration_value: Option<u8>,
    pub(super) repeated_game_pak_delay_configuration_value: Option<u8>,
    pub(super) expected_repeated_game_pak_irq_delay_cycles: u32,
    pub(super) expected_mid_countdown_repeated_game_pak_irq_delay_cycles: u32,
    pub(super) request_initial_game_pak_irq: RequestGamePakIrq,
    pub(super) request_repeated_game_pak_irq: RequestGamePakIrq,
    pub(super) request_mid_countdown_game_pak_irq: RequestGamePakIrq,
}

pub(super) fn build_led_scaled_repeated_game_pak_irq_delay_test_harness(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: ConfigureGamePakIrqDelay,
    request_initial_game_pak_irq: RequestGamePakIrq,
    request_repeated_game_pak_irq: RequestGamePakIrq,
    request_mid_countdown_game_pak_irq: RequestGamePakIrq,
) -> RepeatedGamePakIrqDelayTestHarness {
    RepeatedGamePakIrqDelayTestHarness {
        build_game_pak_test_machine,
        configure_game_pak_irq_delay: Some(configure_game_pak_irq_delay),
        initial_game_pak_delay_configuration_value: Some(REPEATED_REQUEST_INITIAL_LED_LOW_VALUE),
        repeated_game_pak_delay_configuration_value: Some(REPEATED_REQUEST_RETRY_LED_LOW_VALUE),
        expected_repeated_game_pak_irq_delay_cycles: REPEATED_REQUEST_EXPECTED_LED_SCALED_DELAY_CYCLES,
        expected_mid_countdown_repeated_game_pak_irq_delay_cycles: REPEATED_REQUEST_RETRY_LED_SCALED_DELAY_CYCLES,
        request_initial_game_pak_irq,
        request_repeated_game_pak_irq,
        request_mid_countdown_game_pak_irq,
    }
}

pub(super) fn build_direct_repeated_game_pak_irq_delay_test_harness(
    build_game_pak_test_machine: BuildGamePakTestMachine,
    expected_repeated_game_pak_irq_delay_cycles: u32,
    expected_mid_countdown_repeated_game_pak_irq_delay_cycles: u32,
    request_initial_game_pak_irq: RequestGamePakIrq,
    request_repeated_game_pak_irq: RequestGamePakIrq,
    request_mid_countdown_game_pak_irq: RequestGamePakIrq,
) -> RepeatedGamePakIrqDelayTestHarness {
    RepeatedGamePakIrqDelayTestHarness {
        build_game_pak_test_machine,
        configure_game_pak_irq_delay: None,
        initial_game_pak_delay_configuration_value: None,
        repeated_game_pak_delay_configuration_value: None,
        expected_repeated_game_pak_irq_delay_cycles,
        expected_mid_countdown_repeated_game_pak_irq_delay_cycles,
        request_initial_game_pak_irq,
        request_repeated_game_pak_irq,
        request_mid_countdown_game_pak_irq,
    }
}

pub(super) fn assert_repeated_game_pak_requests_do_not_restart_an_active_irq_delay(test_harness: RepeatedGamePakIrqDelayTestHarness) {
    let mut machine = build_machine_with_first_armed_game_pak_irq_delay(test_harness);

    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_REMAINING_CYCLES);
    request_repeated_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_REMAINING_CYCLES));
    assert_only_game_pak_interrupt_requested(&machine);
}

pub(super) fn assert_repeated_game_pak_requests_do_not_replace_a_deferred_irq_delay(test_harness: RepeatedGamePakIrqDelayTestHarness) {
    let mut machine = (test_harness.build_game_pak_test_machine)();
    configure_active_timer0_irq(&mut machine, GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, test_harness.initial_game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(DEFERRED_IRQ_DELAY_REMAINING_CYCLES);

    (test_harness.request_initial_game_pak_irq)(&mut machine);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DEFERRED_IRQ_DELAY_REMAINING_CYCLES));

    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, test_harness.repeated_game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_TIMER0_IRQ_DELAY_REMAINING_CYCLES);
    (test_harness.request_repeated_game_pak_irq)(&mut machine);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(ACTIVE_TIMER0_IRQ_DELAY_REMAINING_CYCLES)
    );

    clear_interrupt_request(&mut machine, GbaInterruptKind::Timer0);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.expected_repeated_game_pak_irq_delay_cycles)
    );
    assert_only_game_pak_interrupt_requested(&machine);
}

pub(super) fn assert_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ie_enables_the_pending_interrupt(
    test_harness: RepeatedGamePakIrqDelayTestHarness
) {
    let mut machine = build_machine_with_first_deferred_game_pak_irq_delay_until_ie_is_enabled(test_harness);
    request_repeated_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, Some(0), None);

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.expected_repeated_game_pak_irq_delay_cycles)
    );
}

pub(super) fn assert_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ime_enables_the_pending_interrupt(
    test_harness: RepeatedGamePakIrqDelayTestHarness
) {
    let mut machine = build_machine_with_first_deferred_game_pak_irq_delay_until_ime_is_enabled(test_harness);
    request_repeated_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, None, Some(0));

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.expected_repeated_game_pak_irq_delay_cycles)
    );
}

pub(super) fn assert_repeated_game_pak_requests_discard_the_first_deferred_irq_delay_if_if_is_cleared_before_ie_is_enabled(
    test_harness: RepeatedGamePakIrqDelayTestHarness
) {
    let mut machine = build_machine_with_first_deferred_game_pak_irq_delay_until_ie_is_enabled(test_harness);
    request_repeated_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, Some(0), None);

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

pub(super) fn assert_repeated_game_pak_requests_discard_the_first_deferred_irq_delay_if_if_is_cleared_before_ime_is_enabled(
    test_harness: RepeatedGamePakIrqDelayTestHarness
) {
    let mut machine = build_machine_with_first_deferred_game_pak_irq_delay_until_ime_is_enabled(test_harness);
    request_repeated_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, None, Some(0));

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

pub(super) fn assert_repeated_game_pak_requests_preserve_the_first_latched_irq_delay_after_ie_is_disabled_mid_countdown(
    test_harness: RepeatedGamePakIrqDelayTestHarness
) {
    let mut machine = build_machine_with_first_latched_game_pak_irq_delay_after_ie_is_disabled(test_harness);
    request_mid_countdown_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.expected_repeated_game_pak_irq_delay_cycles)
    );
}

pub(super) fn assert_repeated_game_pak_requests_preserve_the_first_latched_irq_delay_after_ime_is_disabled_mid_countdown(
    test_harness: RepeatedGamePakIrqDelayTestHarness
) {
    let mut machine = build_machine_with_first_latched_game_pak_irq_delay_after_ime_is_disabled(test_harness);
    request_mid_countdown_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.expected_repeated_game_pak_irq_delay_cycles)
    );
}

pub(super) fn assert_repeated_game_pak_requests_discard_the_first_latched_irq_delay_if_if_is_cleared_before_ie_is_reenabled(
    test_harness: RepeatedGamePakIrqDelayTestHarness
) {
    let mut machine = build_machine_with_first_latched_game_pak_irq_delay_after_ie_is_disabled(test_harness);
    request_mid_countdown_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, Some(0), None);

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

pub(super) fn assert_repeated_game_pak_requests_discard_the_first_latched_irq_delay_if_if_is_cleared_before_ime_is_reenabled(
    test_harness: RepeatedGamePakIrqDelayTestHarness
) {
    let mut machine = build_machine_with_first_latched_game_pak_irq_delay_after_ime_is_disabled(test_harness);
    request_mid_countdown_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, None, Some(0));

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_interrupt_requests(&machine);
}

pub(super) fn assert_repeated_game_pak_requests_replace_a_discarded_latched_irq_delay_with_a_fresh_request_before_ie_is_reenabled(
    test_harness: RepeatedGamePakIrqDelayTestHarness
) {
    let mut machine = build_machine_with_first_latched_game_pak_irq_delay_after_ie_is_disabled(test_harness);

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    assert_no_interrupt_requests(&machine);

    request_mid_countdown_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, Some(0), None);

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.expected_mid_countdown_repeated_game_pak_irq_delay_cycles)
    );
}

pub(super) fn assert_repeated_game_pak_requests_replace_a_discarded_latched_irq_delay_with_a_fresh_request_before_ime_is_reenabled(
    test_harness: RepeatedGamePakIrqDelayTestHarness
) {
    let mut machine = build_machine_with_first_latched_game_pak_irq_delay_after_ime_is_disabled(test_harness);

    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    assert_no_interrupt_requests(&machine);

    request_mid_countdown_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, None, Some(0));

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.expected_mid_countdown_repeated_game_pak_irq_delay_cycles)
    );
}

fn configure_game_pak_irq_delay_if_needed(
    test_harness: RepeatedGamePakIrqDelayTestHarness,
    machine: &mut GbaMachine,
    game_pak_delay_configuration_value: Option<u8>,
) {
    if let (Some(configure_game_pak_irq_delay), Some(configuration_value)) = (test_harness.configure_game_pak_irq_delay, game_pak_delay_configuration_value) {
        configure_game_pak_irq_delay(machine, configuration_value);
    }
}

fn build_game_pak_test_machine_with_interrupt_configuration(
    test_harness: RepeatedGamePakIrqDelayTestHarness,
    enabled_interrupt_mask: u16,
    master_interrupt_enable: u16,
) -> GbaMachine {
    let mut machine = (test_harness.build_game_pak_test_machine)();
    write_interrupt_enable_mask(&mut machine, enabled_interrupt_mask);
    write_master_interrupt_enable(&mut machine, master_interrupt_enable);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;
    machine
}

fn request_initial_game_pak_irq(
    test_harness: RepeatedGamePakIrqDelayTestHarness,
    machine: &mut GbaMachine,
) {
    configure_game_pak_irq_delay_if_needed(test_harness, machine, test_harness.initial_game_pak_delay_configuration_value);
    (test_harness.request_initial_game_pak_irq)(machine);
}

fn request_repeated_game_pak_irq(
    test_harness: RepeatedGamePakIrqDelayTestHarness,
    machine: &mut GbaMachine,
) {
    configure_game_pak_irq_delay_if_needed(test_harness, machine, test_harness.repeated_game_pak_delay_configuration_value);
    (test_harness.request_repeated_game_pak_irq)(machine);
}

fn request_mid_countdown_game_pak_irq(
    test_harness: RepeatedGamePakIrqDelayTestHarness,
    machine: &mut GbaMachine,
) {
    configure_game_pak_irq_delay_if_needed(test_harness, machine, test_harness.repeated_game_pak_delay_configuration_value);
    (test_harness.request_mid_countdown_game_pak_irq)(machine);
}

fn build_machine_with_first_armed_game_pak_irq_delay(test_harness: RepeatedGamePakIrqDelayTestHarness) -> GbaMachine {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, GbaInterruptKind::GamePak.bit_mask(), 1);
    request_initial_game_pak_irq(test_harness, &mut machine);
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(test_harness.expected_repeated_game_pak_irq_delay_cycles)
    );
    machine
}

fn build_machine_with_first_deferred_game_pak_irq_delay_until_ie_is_enabled(test_harness: RepeatedGamePakIrqDelayTestHarness) -> GbaMachine {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, 0, 1);
    request_initial_game_pak_irq(test_harness, &mut machine);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, Some(0), None);
    machine
}

fn build_machine_with_first_deferred_game_pak_irq_delay_until_ime_is_enabled(test_harness: RepeatedGamePakIrqDelayTestHarness) -> GbaMachine {
    let mut machine = build_game_pak_test_machine_with_interrupt_configuration(test_harness, GbaInterruptKind::GamePak.bit_mask(), 0);
    request_initial_game_pak_irq(test_harness, &mut machine);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, None, Some(0));
    machine
}

fn build_machine_with_first_latched_game_pak_irq_delay_after_ie_is_disabled(test_harness: RepeatedGamePakIrqDelayTestHarness) -> GbaMachine {
    let mut machine = build_machine_with_first_armed_game_pak_irq_delay(test_harness);
    write_interrupt_enable_mask(&mut machine, 0);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, Some(0), None);
    machine
}

fn build_machine_with_first_latched_game_pak_irq_delay_after_ime_is_disabled(test_harness: RepeatedGamePakIrqDelayTestHarness) -> GbaMachine {
    let mut machine = build_machine_with_first_armed_game_pak_irq_delay(test_harness);
    write_master_interrupt_enable(&mut machine, 0);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_game_pak_interrupt_state(&machine, None, Some(0));
    machine
}

fn assert_only_game_pak_interrupt_requested(machine: &GbaMachine) {
    assert_game_pak_interrupt_state(machine, None, None);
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
