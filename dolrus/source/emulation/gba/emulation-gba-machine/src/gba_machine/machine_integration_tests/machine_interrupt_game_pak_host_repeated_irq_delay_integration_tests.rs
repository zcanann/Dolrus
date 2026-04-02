use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use super::machine_interrupt_game_pak_active_irq_test_support::configure_active_timer0_irq;
use super::machine_interrupt_game_pak_host_request_irq_delay_test_support::{
    build_host_game_pak_test_machine, clear_interrupt_request, configure_led_scaled_game_pak_delay, request_game_pak_irq_through_host_scan_enable,
    request_game_pak_irq_through_host_scanline_advance, write_interrupt_enable_mask, write_master_interrupt_enable,
};

#[test]
fn host_repeated_game_pak_requests_do_not_restart_an_active_led_scaled_irq_delay() {
    let mut machine = build_host_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_led_scaled_game_pak_delay(&mut machine, 4);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_host_scan_enable(&mut machine);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));

    configure_led_scaled_game_pak_delay(&mut machine, 9);
    request_game_pak_irq_through_host_scanline_advance(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_repeated_game_pak_requests_do_not_replace_a_deferred_led_scaled_irq_delay() {
    let mut machine = build_host_game_pak_test_machine();
    configure_active_timer0_irq(&mut machine, GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::GamePak.bit_mask());
    configure_led_scaled_game_pak_delay(&mut machine, 4);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    request_game_pak_irq_through_host_scan_enable(&mut machine);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    configure_led_scaled_game_pak_delay(&mut machine, 9);
    request_game_pak_irq_through_host_scanline_advance(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));

    clear_interrupt_request(&mut machine, GbaInterruptKind::Timer0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn host_repeated_game_pak_requests_preserve_the_first_deferred_led_scaled_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = build_host_game_pak_test_machine();
    write_master_interrupt_enable(&mut machine, 1);
    configure_led_scaled_game_pak_delay(&mut machine, 4);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_host_scan_enable(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    configure_led_scaled_game_pak_delay(&mut machine, 9);
    request_game_pak_irq_through_host_scanline_advance(&mut machine);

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

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));
}

#[test]
fn host_repeated_game_pak_requests_preserve_the_first_deferred_led_scaled_irq_delay_until_ime_enables_the_pending_interrupt() {
    let mut machine = build_host_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    configure_led_scaled_game_pak_delay(&mut machine, 4);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_host_scan_enable(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    configure_led_scaled_game_pak_delay(&mut machine, 9);
    request_game_pak_irq_through_host_scanline_advance(&mut machine);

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

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));
}

#[test]
fn host_repeated_game_pak_requests_preserve_the_first_latched_led_scaled_irq_delay_after_ie_is_disabled_mid_countdown() {
    let mut machine = build_host_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    configure_led_scaled_game_pak_delay(&mut machine, 4);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_host_scan_enable(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));

    write_interrupt_enable_mask(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    configure_led_scaled_game_pak_delay(&mut machine, 9);
    request_game_pak_irq_through_host_scanline_advance(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));
}

#[test]
fn host_repeated_game_pak_requests_preserve_the_first_latched_led_scaled_irq_delay_after_ime_is_disabled_mid_countdown() {
    let mut machine = build_host_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    configure_led_scaled_game_pak_delay(&mut machine, 4);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_host_scan_enable(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));

    write_master_interrupt_enable(&mut machine, 0);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    configure_led_scaled_game_pak_delay(&mut machine, 9);
    request_game_pak_irq_through_host_scanline_advance(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(15));
}
