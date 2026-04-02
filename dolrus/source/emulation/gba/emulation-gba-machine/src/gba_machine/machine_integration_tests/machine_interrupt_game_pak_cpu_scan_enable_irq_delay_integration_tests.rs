use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use crate::GbaMachine;

use super::machine_interrupt_game_pak_cpu_request_irq_delay_test_support::{
    CPU_LED_LOW_VALUE, CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES, build_cpu_game_pak_test_machine, clear_interrupt_request, configure_led_scaled_game_pak_delay,
    request_game_pak_irq_through_cpu_scan_enable, write_interrupt_enable_mask, write_master_interrupt_enable,
};

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scan_enable(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_use_the_led_register_to_extend_a_newly_armed_game_pak_irq_delay() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_led_scaled_game_pak_delay(&mut machine, 6);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scan_enable(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_preserve_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    configure_led_scaled_game_pak_delay(&mut machine, 6);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scan_enable(&mut machine);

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

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn cpu_game_pak_stores_preserve_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    configure_led_scaled_game_pak_delay(&mut machine, 6);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scan_enable(&mut machine);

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

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(19));
}

#[test]
fn cpu_game_pak_stores_preserve_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active() {
    let mut machine = build_cpu_game_pak_test_machine();
    configure_active_timer0_irq(&mut machine, GbaInterruptKind::Timer0.bit_mask());
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    request_game_pak_irq_through_cpu_scan_enable(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(3));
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

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES)
    );
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scan_enable(&mut machine);
    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_that_enable_e_reader_scan_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scan_enable(&mut machine);
    clear_interrupt_request(&mut machine, GbaInterruptKind::GamePak);
    write_master_interrupt_enable(&mut machine, 1);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), 0);
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_irq_delay_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scan_enable(&mut machine);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES)
    );

    write_interrupt_enable_mask(&mut machine, 0);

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

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES)
    );
}

#[test]
fn cpu_game_pak_irq_delay_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scan_enable(&mut machine);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES)
    );

    write_master_interrupt_enable(&mut machine, 0);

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

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES)
    );
}

fn configure_active_timer0_irq(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), enabled_interrupt_mask)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
}
