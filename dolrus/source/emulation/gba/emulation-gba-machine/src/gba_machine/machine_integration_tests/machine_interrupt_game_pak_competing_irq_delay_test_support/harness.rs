use emulation_gba_interrupts::GbaInterruptKind;

use crate::GbaMachine;

use super::super::super::super::machine_test_support::{initialize_arm7tdmi_instruction_execution, write_word};
use super::super::machine_interrupt_game_pak_direct_request_irq_delay_test_support as direct_request_support;
use super::super::machine_interrupt_game_pak_ereader_irq_delay_test_support::{
    build_e_reader_game_pak_test_machine, configure_e_reader_led_scaled_game_pak_delay,
};
use super::super::machine_interrupt_game_pak_request_irq_delay_test_support::{
    clear_interrupt_request as generic_clear_interrupt_request, write_interrupt_enable_mask as generic_write_interrupt_enable_mask,
    write_master_interrupt_enable as generic_write_master_interrupt_enable,
};
use super::super::{
    machine_interrupt_game_pak_cpu_request_irq_delay_test_support as cpu_request_support,
    machine_interrupt_game_pak_host_request_irq_delay_test_support as host_request_support,
};

pub(crate) type ConfigureActiveIrq = fn(&mut GbaMachine, u16);
type BuildGamePakTestMachine = fn() -> GbaMachine;
type ConfigureGamePakIrqDelay = fn(&mut GbaMachine, u8);
type PrepareGamePakIrq = fn(&mut GbaMachine);
type RequestGamePakIrq = fn(&mut GbaMachine);
type ClearInterruptRequest = fn(&mut GbaMachine, GbaInterruptKind);
type WriteInterruptEnableMask = fn(&mut GbaMachine, u16);
type WriteMasterInterruptEnable = fn(&mut GbaMachine, u16);

pub(super) const ACTIVE_IRQ_DELAY_CYCLES: u32 = 3;
const DEFAULT_LED_LOW_VALUE: u8 = 6;
const DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 19;
pub(super) const POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 7;
const TEST_PROGRAM_ADDRESS: u32 = 0x0200_0500;

#[derive(Clone, Copy)]
pub(crate) struct GamePakCompetingIrqDelayTestHarness {
    build_game_pak_test_machine: BuildGamePakTestMachine,
    configure_game_pak_irq_delay: Option<ConfigureGamePakIrqDelay>,
    default_game_pak_delay_configuration_value: Option<u8>,
    pub(super) default_expected_game_pak_irq_delay_cycles: u32,
    request_game_pak_irq: RequestGamePakIrq,
    prepare_fresh_game_pak_irq: Option<PrepareGamePakIrq>,
    request_fresh_game_pak_irq: RequestGamePakIrq,
    request_post_stale_game_pak_irq: RequestGamePakIrq,
    clear_interrupt_request: ClearInterruptRequest,
    write_interrupt_enable_mask: WriteInterruptEnableMask,
    write_master_interrupt_enable: WriteMasterInterruptEnable,
}

pub(crate) const HOST_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS: GamePakCompetingIrqDelayTestHarness = GamePakCompetingIrqDelayTestHarness {
    build_game_pak_test_machine: build_e_reader_game_pak_test_machine,
    configure_game_pak_irq_delay: Some(configure_e_reader_led_scaled_game_pak_delay),
    default_game_pak_delay_configuration_value: Some(DEFAULT_LED_LOW_VALUE),
    default_expected_game_pak_irq_delay_cycles: DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    request_game_pak_irq: host_request_support::request_game_pak_irq_through_host_scan_enable,
    prepare_fresh_game_pak_irq: Some(host_request_support::prepare_host_scanline_advance_request),
    request_fresh_game_pak_irq: host_request_support::request_game_pak_irq_through_host_scanline_advance,
    request_post_stale_game_pak_irq: host_request_support::request_game_pak_irq_through_host_scanline_advance,
    clear_interrupt_request: generic_clear_interrupt_request,
    write_interrupt_enable_mask: generic_write_interrupt_enable_mask,
    write_master_interrupt_enable: generic_write_master_interrupt_enable,
};

pub(crate) const CPU_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS: GamePakCompetingIrqDelayTestHarness = GamePakCompetingIrqDelayTestHarness {
    build_game_pak_test_machine: build_e_reader_game_pak_test_machine,
    configure_game_pak_irq_delay: Some(configure_e_reader_led_scaled_game_pak_delay),
    default_game_pak_delay_configuration_value: Some(DEFAULT_LED_LOW_VALUE),
    default_expected_game_pak_irq_delay_cycles: DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    request_game_pak_irq: cpu_request_support::request_game_pak_irq_through_cpu_scan_enable,
    prepare_fresh_game_pak_irq: Some(cpu_request_support::prepare_cpu_scanline_advance_request),
    request_fresh_game_pak_irq: cpu_request_support::request_game_pak_irq_through_cpu_scanline_advance,
    request_post_stale_game_pak_irq: cpu_request_support::request_game_pak_irq_through_cpu_scanline_advance,
    clear_interrupt_request: generic_clear_interrupt_request,
    write_interrupt_enable_mask: generic_write_interrupt_enable_mask,
    write_master_interrupt_enable: generic_write_master_interrupt_enable,
};

pub(crate) const DIRECT_GAME_PAK_COMPETING_IRQ_DELAY_TEST_HARNESS: GamePakCompetingIrqDelayTestHarness = GamePakCompetingIrqDelayTestHarness {
    build_game_pak_test_machine: direct_request_support::build_direct_game_pak_test_machine,
    configure_game_pak_irq_delay: None,
    default_game_pak_delay_configuration_value: None,
    default_expected_game_pak_irq_delay_cycles: direct_request_support::DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES,
    request_game_pak_irq: direct_request_support::request_game_pak_interrupt_with_additional_delay,
    prepare_fresh_game_pak_irq: None,
    request_fresh_game_pak_irq: direct_request_support::request_game_pak_interrupt_with_additional_delay,
    request_post_stale_game_pak_irq: direct_request_support::request_game_pak_interrupt_with_additional_delay,
    clear_interrupt_request: generic_clear_interrupt_request,
    write_interrupt_enable_mask: generic_write_interrupt_enable_mask,
    write_master_interrupt_enable: generic_write_master_interrupt_enable,
};

pub(super) fn build_game_pak_test_machine(test_harness: GamePakCompetingIrqDelayTestHarness) -> GbaMachine {
    (test_harness.build_game_pak_test_machine)()
}

pub(super) fn request_game_pak_irq(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    machine: &mut GbaMachine,
) {
    (test_harness.request_game_pak_irq)(machine);
}

pub(super) fn request_post_stale_game_pak_irq(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    machine: &mut GbaMachine,
) {
    (test_harness.request_post_stale_game_pak_irq)(machine);
}

pub(super) fn request_fresh_game_pak_irq(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    machine: &mut GbaMachine,
) {
    (test_harness.request_fresh_game_pak_irq)(machine);
}

pub(super) fn clear_interrupt_request(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    machine: &mut GbaMachine,
    interrupt_kind: GbaInterruptKind,
) {
    (test_harness.clear_interrupt_request)(machine, interrupt_kind);
}

pub(super) fn write_interrupt_enable_mask(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    machine: &mut GbaMachine,
    interrupt_enable_mask: u16,
) {
    (test_harness.write_interrupt_enable_mask)(machine, interrupt_enable_mask);
}

pub(super) fn write_master_interrupt_enable(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    machine: &mut GbaMachine,
    master_interrupt_enable: u16,
) {
    (test_harness.write_master_interrupt_enable)(machine, master_interrupt_enable);
}

pub(super) fn prepare_instruction_execution(machine: &mut GbaMachine) {
    write_word(machine, TEST_PROGRAM_ADDRESS, 0xE3A0_1001);
    write_word(machine, TEST_PROGRAM_ADDRESS + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(machine, TEST_PROGRAM_ADDRESS);
}

pub(super) fn configure_game_pak_irq_delay_if_needed(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    machine: &mut GbaMachine,
    game_pak_delay_configuration_value: Option<u8>,
) {
    if let (Some(configure_game_pak_irq_delay), Some(configuration_value)) = (test_harness.configure_game_pak_irq_delay, game_pak_delay_configuration_value) {
        configure_game_pak_irq_delay(machine, configuration_value);
    }
}

pub(super) fn prepare_fresh_game_pak_irq_if_needed(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    machine: &mut GbaMachine,
) {
    if let Some(prepare_fresh_game_pak_irq) = test_harness.prepare_fresh_game_pak_irq {
        prepare_fresh_game_pak_irq(machine);
    }
}

pub(super) fn default_game_pak_delay_configuration_value(test_harness: GamePakCompetingIrqDelayTestHarness) -> Option<u8> {
    test_harness.default_game_pak_delay_configuration_value
}

pub(crate) fn with_game_pak_irq_delay_override(
    mut test_harness: GamePakCompetingIrqDelayTestHarness,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) -> GamePakCompetingIrqDelayTestHarness {
    test_harness.default_game_pak_delay_configuration_value = game_pak_delay_configuration_value;
    test_harness.default_expected_game_pak_irq_delay_cycles = expected_game_pak_irq_delay_cycles;
    test_harness
}
