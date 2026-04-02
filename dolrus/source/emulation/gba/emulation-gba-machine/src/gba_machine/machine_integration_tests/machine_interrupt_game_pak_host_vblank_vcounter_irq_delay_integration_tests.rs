use emulation_arm_core::ArmPrivilegeMode;
use emulation_gba_interrupts::GbaInterruptKind;

use super::super::super::machine_test_support::{initialize_arm7tdmi_instruction_execution, write_word};
use super::machine_interrupt_game_pak_host_request_irq_delay_test_support::{
    build_host_game_pak_test_machine, clear_interrupt_request, configure_led_scaled_game_pak_delay, request_game_pak_irq_through_host_scan_enable,
    write_interrupt_enable_mask,
};
use super::machine_interrupt_game_pak_test_support::step_until_irq_is_serviced;
use super::machine_interrupt_game_pak_vblank_vcounter_irq_delay_test_support::{
    VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK, VBLANK_VCOUNTER_INTERRUPT_MASK, configure_active_vblank_and_vcounter_irqs,
};

const ACTIVE_IRQ_DELAY_CYCLES: u32 = 3;
const DEFAULT_LED_LOW_VALUE: u8 = 6;
const DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 19;
const POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES: u32 = 7;
const TEST_PROGRAM_ADDRESS: u32 = 0x0200_0570;

#[test]
fn host_game_pak_irq_delay_waits_for_both_competing_ppu_requests_to_clear_before_rearming() {
    let mut machine = build_host_game_pak_test_machine();
    configure_active_vblank_and_vcounter_irqs(&mut machine, VBLANK_VCOUNTER_INTERRUPT_MASK);
    configure_led_scaled_game_pak_delay(&mut machine, DEFAULT_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq_through_host_scan_enable(&mut machine);
    write_interrupt_enable_mask(&mut machine, VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(ACTIVE_IRQ_DELAY_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES)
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
fn host_game_pak_irq_delay_survives_simultaneous_ppu_irq_service_until_both_requests_are_cleared() {
    let mut machine = build_host_game_pak_test_machine();
    configure_active_vblank_and_vcounter_irqs(&mut machine, VBLANK_VCOUNTER_INTERRUPT_MASK);
    write_word(&mut machine, TEST_PROGRAM_ADDRESS, 0xE3A0_1001);
    write_word(&mut machine, TEST_PROGRAM_ADDRESS + 4, 0xE3A0_2002);
    initialize_arm7tdmi_instruction_execution(&mut machine, TEST_PROGRAM_ADDRESS);
    configure_led_scaled_game_pak_delay(&mut machine, DEFAULT_LED_LOW_VALUE);
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(ACTIVE_IRQ_DELAY_CYCLES);

    request_game_pak_irq_through_host_scan_enable(&mut machine);
    write_interrupt_enable_mask(&mut machine, VBLANK_VCOUNTER_GAME_PAK_INTERRUPT_MASK);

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

    clear_interrupt_request(&mut machine, GbaInterruptKind::VBlank);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(POST_IRQ_SERVICE_GAME_PAK_IRQ_DELAY_CYCLES)
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(
                register_bank.interrupt_request(),
                GbaInterruptKind::VCounter.bit_mask() | GbaInterruptKind::GamePak.bit_mask()
            );
            Ok(())
        })
        .unwrap();

    clear_interrupt_request(&mut machine, GbaInterruptKind::VCounter);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(DEFAULT_LED_SCALED_GAME_PAK_IRQ_DELAY_CYCLES)
    );
}
