use emulation_gba_interrupts::GbaInterruptKind;

use super::harness::{
    ACTIVE_IRQ_DELAY_CYCLES, ConfigureActiveIrq, GamePakCompetingIrqDelayTestHarness, build_game_pak_test_machine, clear_interrupt_request,
    configure_game_pak_irq_delay_if_needed, default_game_pak_delay_configuration_value, prepare_fresh_game_pak_irq_if_needed, request_fresh_game_pak_irq,
    request_game_pak_irq, request_post_stale_game_pak_irq, write_interrupt_enable_mask, write_master_interrupt_enable,
};

pub(crate) fn assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_game_pak_irq_delay(
        test_harness,
        active_interrupt_kind,
        configure_active_irq,
        default_game_pak_delay_configuration_value(test_harness),
        test_harness.default_expected_game_pak_irq_delay_cycles,
    );
}

pub(crate) fn assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_game_pak_irq_delay(
        test_harness,
        active_interrupt_kind,
        configure_active_irq,
        default_game_pak_delay_configuration_value(test_harness),
        test_harness.default_expected_game_pak_irq_delay_cycles,
    );
}

pub(crate) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_the_active_request_is_cleared(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_the_active_request_is_cleared_with_game_pak_irq_delay(
        test_harness,
        active_interrupt_kind,
        configure_active_irq,
        default_game_pak_delay_configuration_value(test_harness),
        test_harness.default_expected_game_pak_irq_delay_cycles,
    );
}

pub(crate) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_ime_is_restored(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_ime_is_restored_with_game_pak_irq_delay(
        test_harness,
        active_interrupt_kind,
        configure_active_irq,
        default_game_pak_delay_configuration_value(test_harness),
        test_harness.default_expected_game_pak_irq_delay_cycles,
    );
}

pub(crate) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_game_pak_becomes_enabled_after_the_active_request_is_cleared(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
) {
    assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_game_pak_becomes_enabled_after_the_active_request_is_cleared_with_game_pak_irq_delay(
        test_harness,
        active_interrupt_kind,
        configure_active_irq,
        default_game_pak_delay_configuration_value(test_harness),
        test_harness.default_expected_game_pak_irq_delay_cycles,
    );
}

pub(crate) fn assert_game_pak_irq_delay_rearms_when_game_pak_becomes_enabled_before_the_active_request_is_cleared_with_game_pak_irq_delay(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    game_pak_delay_configuration_value: Option<u8>,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine(test_harness);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask());
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(test_harness, &mut machine);
    write_interrupt_enable_mask(
        test_harness,
        &mut machine,
        active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    clear_interrupt_request(test_harness, &mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

pub(crate) fn assert_game_pak_irq_delay_rearms_when_ime_restores_game_pak_serviceability_after_the_active_request_is_cleared_with_game_pak_irq_delay(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    game_pak_delay_configuration_value: Option<u8>,
    expected_led_scaled_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine(test_harness);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    write_master_interrupt_enable(test_harness, &mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    clear_interrupt_request(test_harness, &mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    write_master_interrupt_enable(test_harness, &mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_led_scaled_delay_cycles));
}

pub(crate) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_the_active_request_is_cleared_with_game_pak_irq_delay(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine(test_harness);
    prepare_fresh_game_pak_irq_if_needed(test_harness, &mut machine);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask());
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_fresh_game_pak_irq(test_harness, &mut machine);
    write_interrupt_enable_mask(
        test_harness,
        &mut machine,
        active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    clear_interrupt_request(test_harness, &mut machine, GbaInterruptKind::GamePak);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), active_interrupt_kind.bit_mask());
            Ok(())
        })
        .unwrap();

    request_post_stale_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(test_harness, &mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
}

pub(crate) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_game_pak_becomes_enabled_after_the_active_request_is_cleared_with_game_pak_irq_delay(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine(test_harness);
    prepare_fresh_game_pak_irq_if_needed(test_harness, &mut machine);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask());
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_fresh_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            assert_eq!(register_bank.interrupt_enable(), active_interrupt_kind.bit_mask());
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(test_harness, &mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), active_interrupt_kind.bit_mask());
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(test_harness, &mut machine, GbaInterruptKind::GamePak);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            assert_eq!(register_bank.interrupt_enable(), active_interrupt_kind.bit_mask());
            Ok(())
        })
        .unwrap();

    request_post_stale_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), active_interrupt_kind.bit_mask());
            Ok(())
        })
        .unwrap();

    write_interrupt_enable_mask(
        test_harness,
        &mut machine,
        active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask(),
    );

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
}

pub(crate) fn assert_game_pak_irq_delay_rearms_with_a_fresh_request_after_the_stale_request_is_cleared_but_before_ime_is_restored_with_game_pak_irq_delay(
    test_harness: GamePakCompetingIrqDelayTestHarness,
    active_interrupt_kind: GbaInterruptKind,
    configure_active_irq: ConfigureActiveIrq,
    game_pak_delay_configuration_value: Option<u8>,
    expected_game_pak_irq_delay_cycles: u32,
) {
    let mut machine = build_game_pak_test_machine(test_harness);
    prepare_fresh_game_pak_irq_if_needed(test_harness, &mut machine);
    configure_active_irq(&mut machine, active_interrupt_kind.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    configure_game_pak_irq_delay_if_needed(test_harness, &mut machine, game_pak_delay_configuration_value);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_fresh_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    write_master_interrupt_enable(test_harness, &mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    clear_interrupt_request(test_harness, &mut machine, GbaInterruptKind::GamePak);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), active_interrupt_kind.bit_mask());
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(test_harness, &mut machine, active_interrupt_kind);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();

    request_post_stale_game_pak_irq(test_harness, &mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    write_master_interrupt_enable(test_harness, &mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(expected_game_pak_irq_delay_cycles));
}
