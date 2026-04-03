use emulation_arm_core::ArmPrivilegeMode;
use emulation_gba_interrupts::GbaInterruptKind;

use super::super::machine_interrupt_game_pak_test_support::step_until_irq_is_serviced;
use super::harness::{
    ACTIVE_IRQ_DELAY_CYCLES, ConfigureActiveIrq, GamePakCompetingIrqDelayTestHarness, POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES, build_game_pak_test_machine,
    clear_interrupt_request, configure_game_pak_irq_delay_if_needed, default_game_pak_delay_configuration_value, prepare_instruction_execution,
    request_game_pak_irq, write_interrupt_enable_mask,
};

pub(crate) fn assert_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_game_pak_irq_delay(
        test_harness,
        active_interrupt_kind,
        configure_active_irq,
        default_game_pak_delay_configuration_value(test_harness),
        test_harness.default_expected_game_pak_irq_delay_cycles,
    );
}

pub(crate) fn assert_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_game_pak_irq_delay(
        test_harness,
        active_interrupt_kind,
        configure_active_irq,
        default_game_pak_delay_configuration_value(test_harness),
        test_harness.default_expected_game_pak_irq_delay_cycles,
    );
}

pub(crate) fn assert_game_pak_irq_delay_survives_irq_service_when_game_pak_is_already_enabled_at_request_time_with_game_pak_irq_delay(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    game_pak_delay_configuration_value: Option<u8>,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine(test_harness);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    prepare_instruction_execution(&mut machine);
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(test_harness, &mut machine);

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

    clear_interrupt_request(test_harness, &mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

pub(crate) fn assert_game_pak_irq_delay_survives_irq_service_until_the_active_request_is_cleared_with_game_pak_irq_delay(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    game_pak_delay_configuration_value: Option<u8>,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine(test_harness);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask());
    prepare_instruction_execution(&mut machine);
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(test_harness, &mut machine);
    write_interrupt_enable_mask(
        test_harness,
        &mut machine,
        active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
    );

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

    clear_interrupt_request(test_harness, &mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}
