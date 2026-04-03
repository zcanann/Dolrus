use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};

use super::super::super::super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT, build_bios_halt_request_machine,
};

pub(super) const REARMED_IRQ_DELAY_REMAINING_CYCLES: u32 = 4;
pub(super) const SAME_STEP_PPU_POST_EDGE_CYCLE_COUNT: u32 = 3;
pub(super) const SERIAL_IRQ_DELAY_REMAINING_CYCLES: u32 = 6;

pub(super) fn build_same_step_irq_rearm_machine() -> crate::GbaMachine {
    build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, Some(ARM_OPCODE_MOV_R2_IMMEDIATE_0X33))
}

pub(super) fn assert_halt_request_enters_low_power(machine: &mut crate::GbaMachine) {
    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
}

pub(super) fn assert_pending_game_pak_delay(machine: &mut crate::GbaMachine) {
    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
    );
}

pub(super) fn assert_pending_serial_delay(machine: &mut crate::GbaMachine) {
    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(SERIAL_IRQ_DELAY_REMAINING_CYCLES));
}

pub(super) fn assert_rearmed_halt_irq_state(
    machine: &crate::GbaMachine,
    expected_interrupt_request_mask: u16,
) {
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(REARMED_IRQ_DELAY_REMAINING_CYCLES));
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.interrupt_request(), expected_interrupt_request_mask);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_irq_entry_after_rearmed_delay(machine: &mut crate::GbaMachine) {
    let irq_entry_step_outcome = machine.step(REARMED_IRQ_DELAY_REMAINING_CYCLES).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0020
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );

    let irq_vector_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_vector_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x33);
}
