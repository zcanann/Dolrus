use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use super::machine_interrupt_game_pak_active_irq_test_support::configure_active_timer0_irq;
use super::machine_interrupt_game_pak_cpu_request_irq_delay_test_support::{
    CPU_LED_LOW_VALUE, CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES, build_cpu_game_pak_test_machine, clear_interrupt_request, configure_led_scaled_game_pak_delay,
    prepare_cpu_scanline_advance_request, request_game_pak_irq_through_cpu_scanline_advance, write_interrupt_enable_mask, write_master_interrupt_enable,
};
use super::machine_interrupt_game_pak_vblank_vcounter_irq_delay_test_support::{
    VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK, VBLANK_VCOUNTER_INTERRUPT_MASK,
    assert_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared,
    assert_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming,
};

const TEST_PROGRAM_ADDRESS: u32 = 0x0200_06A0;

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_rearm_a_pending_irq_delivery_delay_without_waiting_for_a_machine_step() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    prepare_cpu_scanline_advance_request(&mut machine);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scanline_advance(&mut machine);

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
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_use_the_led_register_to_extend_a_newly_armed_game_pak_irq_delay() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    prepare_cpu_scanline_advance_request(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scanline_advance(&mut machine);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES)
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), GbaInterruptKind::GamePak.bit_mask());
            Ok(())
        })
        .unwrap();
}

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_preserve_a_led_scaled_game_pak_irq_delay_until_ie_enables_the_pending_interrupt() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    prepare_cpu_scanline_advance_request(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scanline_advance(&mut machine);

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
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_preserve_a_led_scaled_game_pak_irq_delay_until_ime_enables_the_pending_interrupt() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    prepare_cpu_scanline_advance_request(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scanline_advance(&mut machine);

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

#[test]
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ie_is_enabled() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1))
        .unwrap();
    prepare_cpu_scanline_advance_request(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scanline_advance(&mut machine);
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
fn cpu_game_pak_stores_that_advance_an_e_reader_scanline_discard_a_deferred_led_scaled_game_pak_irq_delay_if_if_is_cleared_before_ime_is_enabled() {
    let mut machine = build_cpu_game_pak_test_machine();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            Ok(())
        })
        .unwrap();
    prepare_cpu_scanline_advance_request(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scanline_advance(&mut machine);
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
fn cpu_scanline_advance_game_pak_irq_delay_restarts_with_the_led_extension_after_ie_is_disabled_and_reenabled_mid_countdown() {
    let mut machine = build_cpu_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    prepare_cpu_scanline_advance_request(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scanline_advance(&mut machine);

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
fn cpu_scanline_advance_game_pak_irq_delay_restarts_with_the_led_extension_after_ime_is_disabled_and_reenabled_mid_countdown() {
    let mut machine = build_cpu_game_pak_test_machine();
    write_interrupt_enable_mask(&mut machine, GbaInterruptKind::GamePak.bit_mask());
    write_master_interrupt_enable(&mut machine, 1);
    prepare_cpu_scanline_advance_request(&mut machine);
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = None;

    request_game_pak_irq_through_cpu_scanline_advance(&mut machine);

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

#[test]
fn cpu_e_reader_scanline_advance_preserves_a_led_scaled_game_pak_irq_delay_while_a_timer_irq_countdown_is_already_active() {
    let mut machine = build_cpu_game_pak_test_machine();
    prepare_cpu_scanline_advance_request(&mut machine);
    configure_active_timer0_irq(&mut machine, GbaInterruptKind::Timer0.bit_mask());
    configure_led_scaled_game_pak_delay(&mut machine, CPU_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(3);

    request_game_pak_irq_through_cpu_scanline_advance(&mut machine);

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
fn cpu_scanline_advance_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming() {
    assert_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming(
        build_cpu_game_pak_test_machine,
        prepare_cpu_scanline_advance_request,
        Some(configure_led_scaled_game_pak_delay),
        request_game_pak_irq_through_cpu_scanline_advance,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_INTERRUPT_MASK,
        Some(VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK),
        Some(CPU_LED_LOW_VALUE),
        CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
    );
}

#[test]
fn cpu_scanline_advance_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared() {
    assert_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared(
        build_cpu_game_pak_test_machine,
        prepare_cpu_scanline_advance_request,
        Some(configure_led_scaled_game_pak_delay),
        request_game_pak_irq_through_cpu_scanline_advance,
        clear_interrupt_request,
        write_interrupt_enable_mask,
        VBLANK_VCOUNTER_INTERRUPT_MASK,
        Some(VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK),
        Some(CPU_LED_LOW_VALUE),
        CPU_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES,
        TEST_PROGRAM_ADDRESS,
    );
}
