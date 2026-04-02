use emulation_arm_core::ArmPrivilegeMode;
use emulation_gba_interrupts::GbaInterruptKind;

use crate::GbaMachine;

use super::super::super::machine_test_support::{initialize_arm7tdmi_instruction_execution, write_word};
use super::machine_interrupt_game_pak_cpu_request_irq_delay_test_support as cpu_request_support;
use super::machine_interrupt_game_pak_direct_request_irq_delay_test_support as direct_request_support;
use super::machine_interrupt_game_pak_host_request_irq_delay_test_support as host_request_support;
use super::machine_interrupt_game_pak_test_support::step_until_irq_is_serviced;

type ConfigureActiveIrq = fn(&mut GbaMachine, u16);
type BuildGamePakTestMachine = fn() -> GbaMachine;
type ConfigureGamePakIrqDelay = fn(&mut GbaMachine, u8);
type RequestGamePakIrq = fn(&mut GbaMachine);
type ClearInterruptRequest = fn(&mut GbaMachine, GbaInterruptKind);
type WriteInterruptEnableMask = fn(&mut GbaMachine, u16);
type WriteMasterInterruptEnable = fn(&mut GbaMachine, u16);

const ACTIVE_IRQ_DELAY_CYCLES: u32 = 3;
const DEFAULT_LED_LOW_VALUE: u8 = 6;
const DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 19;
const POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 7;
const TEST_PROGRAM_ADDRESS: u32 = 0x0200_0500;

#[derive(Clone, Copy)]
struct GamePakCompetingIrqDelayTestHarness {
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    request_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    write_master_interrupt_enable: WriteMasterInterruptEnable,
}

const HOST_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS: GamePakCompetingIrqDelayTestHarness = GamePakCompetingIrqDelayTestHarness {
    build_game_pak_test_machine: host_request_support::build_host_game_pak_test_machine,
    configure_game_pak_irq_delay: Some(host_request_support::configure_led_scaled_game_pak_delay),
    request_game_pak_irq: host_request_support::request_game_pak_irq_through_host_scan_enable,
    clear_interrupt_request: host_request_support::clear_interrupt_request,
    write_interrupt_enable_mask: host_request_support::write_interrupt_enable_mask,
    write_master_interrupt_enable: host_request_support::write_master_interrupt_enable,
};

const CPU_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS: GamePakCompetingIrqDelayTestHarness = GamePakCompetingIrqDelayTestHarness {
    build_game_pak_test_machine: cpu_request_support::build_cpu_game_pak_test_machine,
    configure_game_pak_irq_delay: Some(cpu_request_support::configure_led_scaled_game_pak_delay),
    request_game_pak_irq: cpu_request_support::request_game_pak_irq_through_cpu_scan_enable,
    clear_interrupt_request: cpu_request_support::clear_interrupt_request,
    write_interrupt_enable_mask: cpu_request_support::write_interrupt_enable_mask,
    write_master_interrupt_enable: cpu_request_support::write_master_interrupt_enable,
};

const DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS: GamePakCompetingIrqDelayTestHarness = GamePakCompetingIrqDelayTestHarness {
    build_game_pak_test_machine: direct_request_support::build_direct_game_pak_test_machine,
    configure_game_pak_irq_delay: None,
    request_game_pak_irq: direct_request_support::request_game_pak_interrupt_with_additional_delay,
    clear_interrupt_request: direct_request_support::clear_interrupt_request,
    write_interrupt_enable_mask: direct_request_support::write_interrupt_enable_mask,
    write_master_interrupt_enable: direct_request_support::write_master_interrupt_enable,
};

pub(super) fn assert_host_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay(
        HOST_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(DEFAULT_LED_LOW_VALUE),
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_host_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay(
        HOST_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(DEFAULT_LED_LOW_VALUE),
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_host_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay(
        HOST_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(DEFAULT_LED_LOW_VALUE),
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_host_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay(
        HOST_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(DEFAULT_LED_LOW_VALUE),
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay(
        CPU_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(DEFAULT_LED_LOW_VALUE),
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay(
        CPU_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(led_low_value),
        expected_led_scaled_delay_cycles,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay(
        CPU_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(DEFAULT_LED_LOW_VALUE),
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay(
        CPU_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(led_low_value),
        expected_led_scaled_delay_cycles,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay(
        CPU_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(DEFAULT_LED_LOW_VALUE),
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    assert_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay(
        CPU_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(led_low_value),
        expected_led_scaled_delay_cycles,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay(
        CPU_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(DEFAULT_LED_LOW_VALUE),
        DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_cpu_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    led_low_value: u8,
    expected_led_scaled_delay_cycles: u32,
) {
    assert_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay(
        CPU_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        Some(led_low_value),
        expected_led_scaled_delay_cycles,
    );
}

pub(super) fn assert_direct_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        None,
        direct_request_support::DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_direct_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        None,
        direct_request_support::DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_direct_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        None,
        direct_request_support::DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    );
}

pub(super) fn assert_direct_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay(
        DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS,
        active_interrupt_kind,
        configure_active_irq,
        None,
        direct_request_support::DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    );
}

fn assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_led_scaled_delay(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    game_pak_delay_configuration_value: Option<u8>,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = (test_harness.build_game_pak_test_machine)();
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask());
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    (test_harness.request_game_pak_irq)(&mut machine);
    (test_harness.write_interrupt_enable_mask)(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    (test_harness.clear_interrupt_request)(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

fn assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_led_scaled_delay(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    game_pak_delay_configuration_value: Option<u8>,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = (test_harness.build_game_pak_test_machine)();
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    (test_harness.request_game_pak_irq)(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    (test_harness.write_master_interrupt_enable)(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    (test_harness.clear_interrupt_request)(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    (test_harness.write_master_interrupt_enable)(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

fn assert_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_led_scaled_delay(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    game_pak_delay_configuration_value: Option<u8>,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = (test_harness.build_game_pak_test_machine)();
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    prepare_instruction_execution(&mut machine);
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    (test_harness.request_game_pak_irq)(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES)
    );

    (test_harness.clear_interrupt_request)(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

fn assert_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_led_scaled_delay(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    game_pak_delay_configuration_value: Option<u8>,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = (test_harness.build_game_pak_test_machine)();
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask());
    prepare_instruction_execution(&mut machine);
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    (test_harness.request_game_pak_irq)(&mut machine);
    (test_harness.write_interrupt_enable_mask)(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());

    step_until_irq_is_serviced(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES)
    );

    (test_harness.clear_interrupt_request)(&mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

fn prepare_instruction_execution(machine: &mut GbaMachine) {
    write_word(machine, TEST_PROGRAM_ADDRESS, 0xE3A0_1001);
    write_word(machine, TEST_PROGRAM_ADDRESS + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(machine, TEST_PROGRAM_ADDRESS);
}

fn configure_game_pak_irq_delay_if_needed(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    machine: &mut GbaMachine,
    game_pak_delay_configuration_value: Option<u8>,
) {
    if let (Some(configure_game_pak_irq_delay), Some(configuration_value)) = (test_harness.configure_game_pak_irq_delay, game_pak_delay_configuration_value) {
        configure_game_pak_irq_delay(machine, configuration_value);
    }
}
