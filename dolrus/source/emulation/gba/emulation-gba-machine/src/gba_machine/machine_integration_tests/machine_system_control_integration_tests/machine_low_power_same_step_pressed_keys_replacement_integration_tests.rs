use emulation_gba_interrupts::GbaInterruptKind;

use super::super::machine_test_support::step_machine_until_executed_arm7tdmi_instruction_count;
use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, arm_keypad_wake_interrupt, arm_timer0_interrupt,
    assert_interrupt_request_is_clear_when_cpu_irq_is_masked, assert_interrupt_request_is_clear_when_ime_is_clear, assert_irq_entry_after_cpu_irq_is_unmasked,
    assert_irq_entry_after_ime_is_reenabled_via_cpu_store, assert_pending_interrupt_state_when_cpu_irq_is_masked,
    assert_pending_interrupt_state_when_ime_is_clear, build_bios_halt_request_machine, build_bios_stop_request_machine, clear_interrupt_request_via_cpu_store,
    clear_master_interrupt_enable, enter_stop_state, mask_cpu_interrupts, rearm_keypad_interrupt_via_pressed_keys_mask_preserving_current_ime,
    request_keypad_interrupt_via_pressed_keys_mask_preserving_current_ime,
};
use crate::GbaMachine;

const PRESSED_KEYS_REPLACEMENT_INTERRUPT_MASK: u16 = GbaInterruptKind::Keypad.bit_mask();

fn request_same_step_pressed_keys_replacement(machine: &mut GbaMachine) {
    request_keypad_interrupt_via_pressed_keys_mask_preserving_current_ime(machine);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
}

fn rearm_same_step_pressed_keys_replacement(machine: &mut GbaMachine) {
    rearm_keypad_interrupt_via_pressed_keys_mask_preserving_current_ime(machine);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
}

#[test]
fn halted_machine_services_a_same_step_keypad_irq_from_a_bulk_pressed_keys_update_after_a_stale_timer0_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake()
 {
    let mut machine = build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);

    mask_cpu_interrupts(&mut machine);
    arm_timer0_interrupt(&mut machine);

    let resumed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, GbaInterruptKind::Timer0.bit_mask());

    clear_interrupt_request_via_cpu_store(&mut machine, GbaInterruptKind::Timer0.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_interrupt_request_is_clear_when_cpu_irq_is_masked(&machine, GbaInterruptKind::Timer0.bit_mask());

    request_same_step_pressed_keys_replacement(&mut machine);

    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, PRESSED_KEYS_REPLACEMENT_INTERRUPT_MASK);
    assert_irq_entry_after_cpu_irq_is_unmasked(&mut machine, PRESSED_KEYS_REPLACEMENT_INTERRUPT_MASK, 6);
}

#[test]
fn halted_machine_services_a_same_step_keypad_irq_from_a_bulk_pressed_keys_update_after_a_stale_timer0_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake()
 {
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

    request_same_step_pressed_keys_replacement(&mut machine);

    assert_pending_interrupt_state_when_ime_is_clear(&machine, PRESSED_KEYS_REPLACEMENT_INTERRUPT_MASK);
    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, PRESSED_KEYS_REPLACEMENT_INTERRUPT_MASK, 7);
}

#[test]
fn stopped_machine_services_a_same_step_keypad_irq_from_a_bulk_pressed_keys_update_after_a_stale_keypad_wake_irq_is_cleared_before_cpu_irq_is_unmasked_following_a_low_power_wake()
 {
    let mut machine = build_bios_stop_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33));

    enter_stop_state(&mut machine);
    mask_cpu_interrupts(&mut machine);
    arm_keypad_wake_interrupt(&mut machine);

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, GbaInterruptKind::Keypad.bit_mask());

    clear_interrupt_request_via_cpu_store(&mut machine, GbaInterruptKind::Keypad.bit_mask());

    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_interrupt_request_is_clear_when_cpu_irq_is_masked(&machine, GbaInterruptKind::Keypad.bit_mask());

    rearm_same_step_pressed_keys_replacement(&mut machine);

    assert_pending_interrupt_state_when_cpu_irq_is_masked(&machine, PRESSED_KEYS_REPLACEMENT_INTERRUPT_MASK);
    assert_irq_entry_after_cpu_irq_is_unmasked(&mut machine, PRESSED_KEYS_REPLACEMENT_INTERRUPT_MASK, 6);
}

#[test]
fn stopped_machine_services_a_same_step_keypad_irq_from_a_bulk_pressed_keys_update_after_a_stale_keypad_wake_irq_is_cleared_before_ime_is_reenabled_following_a_low_power_wake()
 {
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

    rearm_same_step_pressed_keys_replacement(&mut machine);

    assert_pending_interrupt_state_when_ime_is_clear(&machine, PRESSED_KEYS_REPLACEMENT_INTERRUPT_MASK);
    assert_irq_entry_after_ime_is_reenabled_via_cpu_store(&mut machine, PRESSED_KEYS_REPLACEMENT_INTERRUPT_MASK, 7);
}
