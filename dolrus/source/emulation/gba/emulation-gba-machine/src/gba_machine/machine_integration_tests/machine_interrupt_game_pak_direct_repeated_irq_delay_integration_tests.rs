use emulation_gba_interrupts::GbaInterruptKind;

use super::machine_interrupt_game_pak_active_irq_test_support::configure_active_timer0_irq;
use super::machine_interrupt_game_pak_direct_request_irq_delay_test_support::{
    DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES, build_direct_game_pak_test_machine, clear_interrupt_request, request_game_pak_interrupt_with_additional_delay,
    write_interrupt_enable_mask, write_master_interrupt_enable,
};

#[test]
fn direct_repeated_game_pak_requests_do_not_restart_an_active_irq_delay_with_additional_cycles() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));

    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(5);
    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(5));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn direct_repeated_game_pak_requests_do_not_replace_a_deferred_irq_delay_with_additional_cycles() {
    let mut machine = build_direct_game_pak_test_machine();
    configure_active_timer0_irq(&mut machine, GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    request_game_pak_interrupt_with_additional_delay(&mut machine);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(2);
    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(2));

    clear_interrupt_request(&mut machine, GbaInterruptKind::Timer0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn direct_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = build_direct_game_pak_test_machine();
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));
}

#[test]
fn direct_repeated_game_pak_requests_preserve_the_first_deferred_irq_delay_until_ime_enables_the_pending_interrupt() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            Ok(())
        })
        .unwrap();

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));
}

#[test]
fn direct_repeated_game_pak_requests_preserve_the_latched_direct_extension_after_ie_is_disabled_mid_countdown() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));

    write_interrupt_enable_mask(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine.request_game_pak_interrupt().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));
}

#[test]
fn direct_repeated_game_pak_requests_preserve_the_latched_direct_extension_after_ime_is_disabled_mid_countdown() {
    let mut machine = build_direct_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_interrupt_with_additional_delay(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));

    write_master_interrupt_enable(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    machine.request_game_pak_interrupt().unwrap();

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(DIRECT_GAME_PAK_TOTAL_IRQ_DELAY_CYCLES));
}
