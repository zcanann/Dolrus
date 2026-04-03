use emulation_gba_interrupts::GbaInterruptKind;

use super::super::machine_test_support::step_machine_until_executed_arm7tdmi_instruction_count;
use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT, arm_configured_game_pak_interrupt,
    arm_keypad_wake_interrupt, arm_timer0_interrupt, assert_interrupt_request_is_clear_when_ime_is_clear,
    assert_irq_entry_after_ime_is_reenabled_via_cpu_store, assert_pending_interrupt_state_when_ime_is_clear, build_bios_halt_request_machine,
    build_bios_stop_request_machine, clear_interrupt_request_via_cpu_store, clear_master_interrupt_enable, enter_stop_state,
    request_configured_game_pak_interrupt_preserving_current_ime, request_serial_interrupt_preserving_current_ime,
    request_timer0_interrupt_preserving_current_ime,
};

#[test]
fn halted_machine_services_a_fresh_serial_irq_after_a_stale_timer_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake() {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);

    clear_master_interrupt_enable(&mut machine);
    arm_timer0_interrupt(&mut machine);
    clear_master_interrupt_enable(&mut machine);

    let resumed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::Timer0.bit_mask());

    clear_interrupt_request_via_cpu_store(&mut machine, GbaInterruptKind::Timer0.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_interrupt_request_is_clear_when_ime_is_clear(&machine, GbaInterruptKind::Timer0.bit_mask());

    request_serial_interrupt_preserving_current_ime(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::Serial.bit_mask());

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, GbaInterruptKind::Serial.bit_mask(), 7);
}

#[test]
fn halted_machine_services_a_fresh_configured_game_pak_irq_after_a_stale_configured_game_pak_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake()
{
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);

    clear_master_interrupt_enable(&mut machine);
    arm_configured_game_pak_interrupt(&mut machine);
    clear_master_interrupt_enable(&mut machine);

    let resumed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine.pending_game_pak_irq_entry_delay_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 7)
    );
    assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::GamePak.bit_mask());

    clear_interrupt_request_via_cpu_store(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    assert_interrupt_request_is_clear_when_ime_is_clear(&machine, GbaInterruptKind::GamePak.bit_mask());

    request_configured_game_pak_interrupt_preserving_current_ime(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine.pending_game_pak_irq_entry_delay_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 7)
    );
    assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::GamePak.bit_mask());

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, GbaInterruptKind::GamePak.bit_mask(), CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT);
}

#[test]
fn stopped_machine_services_a_fresh_timer_irq_after_a_stale_keypad_wake_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake() {
    let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    enter_stop_state(&mut machine);
    clear_master_interrupt_enable(&mut machine);
    arm_keypad_wake_interrupt(&mut machine);
    clear_master_interrupt_enable(&mut machine);

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::Keypad.bit_mask());

    clear_interrupt_request_via_cpu_store(&mut machine, GbaInterruptKind::Keypad.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_interrupt_request_is_clear_when_ime_is_clear(&machine, GbaInterruptKind::Keypad.bit_mask());

    request_timer0_interrupt_preserving_current_ime(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::Timer0.bit_mask());

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, GbaInterruptKind::Timer0.bit_mask(), 7);
}

#[test]
fn stopped_machine_services_a_fresh_configured_game_pak_irq_after_a_stale_game_pak_wake_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake() {
    let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    enter_stop_state(&mut machine);
    clear_master_interrupt_enable(&mut machine);
    arm_configured_game_pak_interrupt(&mut machine);
    clear_master_interrupt_enable(&mut machine);

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine.pending_game_pak_irq_entry_delay_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 7)
    );
    assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::GamePak.bit_mask());

    clear_interrupt_request_via_cpu_store(&mut machine, GbaInterruptKind::GamePak.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.pending_game_pak_irq_entry_delay_cycles, None);
    assert_interrupt_request_is_clear_when_ime_is_clear(&machine, GbaInterruptKind::GamePak.bit_mask());

    request_configured_game_pak_interrupt_preserving_current_ime(&mut machine);

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine.pending_game_pak_irq_entry_delay_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 7)
    );
    assert_pending_interrupt_state_when_ime_is_clear(&machine, GbaInterruptKind::GamePak.bit_mask());

    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, GbaInterruptKind::GamePak.bit_mask(), CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT);
}
