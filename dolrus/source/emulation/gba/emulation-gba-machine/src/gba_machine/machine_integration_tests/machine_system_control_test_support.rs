use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_input::GbaKey;
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_REGISTER_HALTCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET,
};
use emulation_gba_serial::GbaSerialJoybusCommand;

use super::super::super::{GbaMachine, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState};
use super::super::machine_test_support::{
    GBA_IO_START_ADDRESS, initialize_arm7tdmi_instruction_execution, step_machine_until_executed_arm7tdmi_instruction_count,
};

pub(super) const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
pub(super) const GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS: u32 = 0x0000_0000;
pub(super) const GBA_IRQ_VECTOR_ADDRESS: usize = 0x0000_0018;
pub(super) const ARM_OPCODE_MOV_R0_IMMEDIATE_0X80: u32 = 0xE3A0_0080;
pub(super) const ARM_OPCODE_STRB_R0_TO_R1: u32 = 0xE5C1_0000;
pub(super) const ARM_OPCODE_STRB_R0_TO_R2: u32 = 0xE5C2_0000;
pub(super) const ARM_OPCODE_MOV_R2_IMMEDIATE_0X11: u32 = 0xE3A0_2011;
pub(super) const ARM_OPCODE_MOV_R2_IMMEDIATE_0X33: u32 = 0xE3A0_2033;
pub(super) const ARM_OPCODE_MOV_R3_IMMEDIATE_0X11: u32 = 0xE3A0_3011;
pub(super) const CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT: u32 = 17;
pub(super) const CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES: u32 = CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 7;

pub(super) fn build_bios_stop_request_machine(
    post_stop_instruction: u32,
    irq_vector_instruction: Option<u32>,
) -> GbaMachine {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_MOV_R0_IMMEDIATE_0X80.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[0x0008..0x000C].copy_from_slice(&post_stop_instruction.to_le_bytes());
    if let Some(irq_vector_instruction) = irq_vector_instruction {
        bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&irq_vector_instruction.to_le_bytes());
    }

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_HALTCNT_OFFSET)))
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();
    machine
}

pub(super) fn build_bios_halt_request_machine(
    post_halt_instruction: u32,
    irq_vector_instruction: Option<u32>,
) -> GbaMachine {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&post_halt_instruction.to_le_bytes());
    if let Some(irq_vector_instruction) = irq_vector_instruction {
        bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&irq_vector_instruction.to_le_bytes());
    }

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_HALTCNT_OFFSET))
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();
    machine
}

pub(super) fn enter_stop_state(machine: &mut GbaMachine) {
    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(machine, 2);

    assert_eq!(executed_instruction_count, 2);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
}

pub(super) fn assert_halted_machine_resumes_mainline_execution_when_serviceable_irq_loses_serviceability_mid_countdown(
    machine: &mut GbaMachine,
    pending_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_first_step: u32,
    arm_pending_interrupt: impl FnOnce(&mut GbaMachine),
    make_interrupt_non_serviceable: impl FnOnce(&mut GbaMachine),
    assert_register_bank_state: impl FnOnce(&GbaMachine, u16),
) {
    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    arm_pending_interrupt(machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_first_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    make_interrupt_non_serviceable(machine);

    let resumed_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0010
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
    assert_register_bank_state(machine, pending_interrupt_mask);
}

pub(super) fn assert_stopped_machine_resumes_mainline_execution_when_serviceable_wake_irq_loses_serviceability_mid_countdown(
    machine: &mut GbaMachine,
    wake_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_first_step: u32,
    arm_wake_interrupt: impl FnOnce(&mut GbaMachine),
    make_interrupt_non_serviceable: impl FnOnce(&mut GbaMachine),
    assert_register_bank_state: impl FnOnce(&GbaMachine, u16),
) {
    enter_stop_state(machine);
    arm_wake_interrupt(machine);

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_first_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    make_interrupt_non_serviceable(machine);

    let resumed_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0014
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
    assert_register_bank_state(machine, wake_interrupt_mask);
}

pub(super) fn clear_master_interrupt_enable(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0))
        .unwrap();
}

pub(super) fn enable_master_interrupt_enable_via_cpu_store(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                1,
            )
        })
        .unwrap();
}

pub(super) fn mask_cpu_interrupts(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_irq_disabled(true);
            register_file.apply_cpsr(program_status_register)
        })
        .unwrap();
}

pub(super) fn unmask_cpu_interrupts(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_irq_disabled(false);
            register_file.apply_cpsr(program_status_register)
        })
        .unwrap();
}

pub(super) fn clear_interrupt_enable(
    machine: &mut GbaMachine,
    interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            let retained_interrupt_enable = register_bank.interrupt_enable() & !interrupt_mask;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), retained_interrupt_enable)
        })
        .unwrap();
}

pub(super) fn restore_interrupt_enable(
    machine: &mut GbaMachine,
    interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            let restored_interrupt_enable = register_bank.interrupt_enable() | interrupt_mask;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), restored_interrupt_enable)
        })
        .unwrap();
}

pub(super) fn clear_interrupt_request(
    machine: &mut GbaMachine,
    interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), interrupt_mask))
        .unwrap();
}

pub(super) fn clear_interrupt_request_via_cpu_store(
    machine: &mut GbaMachine,
    interrupt_mask: u16,
) {
    machine
        .with_arm7tdmi_memory(|memory| {
            memory.store(
                GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                u32::from(interrupt_mask),
            )
        })
        .unwrap();
}

pub(super) fn assert_pending_interrupt_state_when_ime_is_clear(
    machine: &GbaMachine,
    pending_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            assert_eq!(register_bank.interrupt_enable(), pending_interrupt_mask);
            assert_eq!(register_bank.interrupt_request(), pending_interrupt_mask);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_interrupt_request_is_clear_when_ime_is_clear(
    machine: &GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 0);
            assert_eq!(register_bank.interrupt_enable() & enabled_interrupt_mask, enabled_interrupt_mask);
            assert_eq!(register_bank.interrupt_request() & enabled_interrupt_mask, 0);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_pending_interrupt_state_when_cpu_irq_is_masked(
    machine: &GbaMachine,
    pending_interrupt_mask: u16,
) {
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .irq_disabled()
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            assert_eq!(register_bank.interrupt_enable() & pending_interrupt_mask, pending_interrupt_mask);
            assert_eq!(register_bank.interrupt_request() & pending_interrupt_mask, pending_interrupt_mask);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_interrupt_request_is_clear_when_cpu_irq_is_masked(
    machine: &GbaMachine,
    enabled_interrupt_mask: u16,
) {
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .irq_disabled()
    );
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            assert_eq!(register_bank.interrupt_enable() & enabled_interrupt_mask, enabled_interrupt_mask);
            assert_eq!(register_bank.interrupt_request() & enabled_interrupt_mask, 0);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_pending_interrupt_state_when_request_is_clear(
    machine: &GbaMachine,
    enabled_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            assert_eq!(register_bank.interrupt_enable() & enabled_interrupt_mask, enabled_interrupt_mask);
            assert_eq!(register_bank.interrupt_request() & enabled_interrupt_mask, 0);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_pending_interrupt_state_when_requested(
    machine: &GbaMachine,
    pending_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            assert_eq!(register_bank.interrupt_enable() & pending_interrupt_mask, pending_interrupt_mask);
            assert_eq!(register_bank.interrupt_request() & pending_interrupt_mask, pending_interrupt_mask);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_pending_interrupt_state_when_ie_is_clear(
    machine: &GbaMachine,
    pending_interrupt_mask: u16,
) {
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.master_interrupt_enable(), 1);
            assert_eq!(register_bank.interrupt_enable() & pending_interrupt_mask, 0);
            assert_eq!(register_bank.interrupt_request(), pending_interrupt_mask);
            Ok(())
        })
        .unwrap();
}

pub(super) fn assert_irq_entry_after_cpu_irq_is_unmasked(
    machine: &mut GbaMachine,
    pending_interrupt_mask: u16,
    expected_rearmed_irq_delay_remaining_cycles: u32,
) {
    unmask_cpu_interrupts(machine);

    let rearmed_step_outcome = machine.step(1).unwrap();

    assert_eq!(rearmed_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_rearmed_irq_delay_remaining_cycles)
    );
    assert_pending_interrupt_state_when_requested(machine, pending_interrupt_mask);

    let irq_entry_step_outcome = machine
        .step(expected_rearmed_irq_delay_remaining_cycles)
        .unwrap();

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

pub(super) fn assert_irq_delivery_does_not_rearm_after_cpu_irq_is_unmasked(machine: &mut GbaMachine) {
    unmask_cpu_interrupts(machine);

    let post_unmask_step_outcome = machine.step(1).unwrap();

    assert_eq!(post_unmask_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
    assert_ne!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0020
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
}

pub(super) fn assert_irq_entry_after_ime_is_reenabled_via_cpu_store(
    machine: &mut GbaMachine,
    pending_interrupt_mask: u16,
    expected_rearmed_irq_delay_remaining_cycles: u32,
) {
    enable_master_interrupt_enable_via_cpu_store(machine);

    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_rearmed_irq_delay_remaining_cycles)
    );
    assert_pending_interrupt_state_when_requested(machine, pending_interrupt_mask);

    let irq_entry_step_outcome = machine
        .step(expected_rearmed_irq_delay_remaining_cycles)
        .unwrap();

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

pub(super) fn assert_irq_delivery_does_not_rearm_after_ime_is_reenabled_via_cpu_store(
    machine: &mut GbaMachine,
    enabled_interrupt_mask: u16,
) {
    enable_master_interrupt_enable_via_cpu_store(machine);

    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_pending_interrupt_state_when_request_is_clear(machine, enabled_interrupt_mask);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
    assert_ne!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0020
    );
}

pub(super) fn assert_halted_machine_stays_in_low_power_when_serviceable_irq_loses_ie_mid_countdown(
    machine: &mut GbaMachine,
    pending_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_rearming_step: u32,
    arm_pending_interrupt: impl FnOnce(&mut GbaMachine),
) {
    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    arm_pending_interrupt(machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    clear_interrupt_enable(machine, pending_interrupt_mask);

    let waiting_step_outcome = machine.step(1).unwrap();

    assert_eq!(waiting_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_ie_is_clear(machine, pending_interrupt_mask);

    restore_interrupt_enable(machine, pending_interrupt_mask);

    let rearmed_step_outcome = machine.step(1).unwrap();

    assert_eq!(rearmed_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_rearming_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
}

pub(super) fn assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown(
    machine: &mut GbaMachine,
    cleared_interrupt_mask: u16,
    rearmed_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_rearming_step: u32,
    arm_pending_interrupt: impl FnOnce(&mut GbaMachine),
    rearm_pending_interrupt: impl FnOnce(&mut GbaMachine),
) {
    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    arm_pending_interrupt(machine);

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    clear_interrupt_request(machine, cleared_interrupt_mask);

    let waiting_step_outcome = machine.step(1).unwrap();

    assert_eq!(waiting_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_request_is_clear(machine, cleared_interrupt_mask);

    rearm_pending_interrupt(machine);

    let rearmed_step_outcome = machine.step(1).unwrap();

    assert_eq!(rearmed_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_rearming_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_requested(machine, rearmed_interrupt_mask);
}

pub(super) fn assert_stopped_machine_stays_in_low_power_when_serviceable_wake_irq_loses_ie_mid_countdown(
    machine: &mut GbaMachine,
    wake_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_rearming_step: u32,
    arm_wake_interrupt: impl FnOnce(&mut GbaMachine),
) {
    enter_stop_state(machine);
    arm_wake_interrupt(machine);

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_rearming_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    clear_interrupt_enable(machine, wake_interrupt_mask);

    let waiting_step_outcome = machine.step(1).unwrap();

    assert_eq!(waiting_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_ie_is_clear(machine, wake_interrupt_mask);

    restore_interrupt_enable(machine, wake_interrupt_mask);

    let rearmed_step_outcome = machine.step(1).unwrap();

    assert_eq!(rearmed_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_rearming_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
}

pub(super) fn assert_stopped_machine_stays_in_low_power_and_rearms_when_wake_irq_loses_if_mid_countdown(
    machine: &mut GbaMachine,
    cleared_wake_interrupt_mask: u16,
    rearmed_wake_interrupt_mask: u16,
    expected_irq_delay_remaining_cycles_after_rearming_step: u32,
    arm_wake_interrupt: impl FnOnce(&mut GbaMachine),
    rearm_wake_interrupt: impl FnOnce(&mut GbaMachine),
) {
    enter_stop_state(machine);
    arm_wake_interrupt(machine);

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    clear_interrupt_request(machine, cleared_wake_interrupt_mask);

    let waiting_step_outcome = machine.step(1).unwrap();

    assert_eq!(waiting_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_request_is_clear(machine, cleared_wake_interrupt_mask);

    rearm_wake_interrupt(machine);

    let rearmed_step_outcome = machine.step(1).unwrap();

    assert_eq!(rearmed_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(expected_irq_delay_remaining_cycles_after_rearming_step)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_pending_interrupt_state_when_requested(machine, rearmed_wake_interrupt_mask);
}

pub(super) fn arm_keypad_wake_interrupt(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Keypad.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    assert_eq!(machine.write_key_control(0x4001).unwrap(), 0x4001);
    assert!(machine.press_key(GbaKey::A).unwrap());
}

pub(super) fn rearm_keypad_wake_interrupt(machine: &mut GbaMachine) {
    assert!(!machine.release_key(GbaKey::A).unwrap());
    assert!(machine.press_key(GbaKey::A).unwrap());
}

pub(super) fn request_keypad_interrupt_preserving_current_ime(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Keypad.bit_mask()))
        .unwrap();
    assert_eq!(machine.write_key_control(0x4001).unwrap(), 0x4001);
    assert!(machine.press_key(GbaKey::A).unwrap());
}

pub(super) fn rearm_keypad_interrupt_preserving_current_ime(machine: &mut GbaMachine) {
    assert!(!machine.release_key(GbaKey::A).unwrap());
    assert!(machine.press_key(GbaKey::A).unwrap());
}

pub(super) fn press_key_a_without_keypad_interrupt_configuration(machine: &mut GbaMachine) {
    assert!(!machine.press_key(GbaKey::A).unwrap());
}

pub(super) fn request_keypad_interrupt_via_key_control_preserving_current_ime(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Keypad.bit_mask()))
        .unwrap();
    assert_eq!(machine.write_key_control(0x4001).unwrap(), 0x4001);
}

pub(super) fn request_keypad_interrupt_via_pressed_keys_mask_preserving_current_ime(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Keypad.bit_mask()))
        .unwrap();
    assert_eq!(machine.write_key_control(0x4001).unwrap(), 0x4001);
    assert!(machine.set_pressed_keys(GbaKey::A.bit_mask()).unwrap());
}

pub(super) fn rearm_keypad_interrupt_via_pressed_keys_mask_preserving_current_ime(machine: &mut GbaMachine) {
    assert!(!machine.set_pressed_keys(0).unwrap());
    assert!(machine.set_pressed_keys(GbaKey::A.bit_mask()).unwrap());
}

pub(super) fn arm_timer0_interrupt(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
}

pub(super) fn request_timer0_interrupt_preserving_current_ime(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
}

pub(super) fn arm_serial_wake_interrupt(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    arm_serial_joybus_receive_interrupt(machine);
}

pub(super) fn request_serial_interrupt_preserving_current_ime(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Serial.bit_mask()))
        .unwrap();
    arm_serial_joybus_receive_interrupt(machine);
}

pub(super) fn arm_configured_game_pak_interrupt(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();
}

pub(super) fn request_configured_game_pak_interrupt_preserving_current_ime(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask()))
        .unwrap();
    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();
}

pub(super) fn arm_game_pak_wake_interrupt(machine: &mut GbaMachine) {
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();
    machine.request_game_pak_interrupt().unwrap();
}

pub(super) fn arm_serial_joybus_receive_interrupt(machine: &mut GbaMachine) {
    machine.write_serial_mode_control(0xC000).unwrap();
    assert_eq!(machine.write_serial_joybus_control(0x0040).unwrap(), 0x0040);
    assert!(
        machine
            .execute_serial_joybus_command(GbaSerialJoybusCommand::Receive { received_data: 0x1122_3344 })
            .unwrap()
            .interrupt_requested()
    );
}

pub(super) fn rearm_serial_joybus_receive_interrupt(machine: &mut GbaMachine) {
    machine.write_serial_mode_control(0xC000).unwrap();
    assert_ne!(machine.write_serial_joybus_control(0x0040).unwrap() & 0x0040, 0);
    assert!(
        machine
            .execute_serial_joybus_command(GbaSerialJoybusCommand::Receive { received_data: 0x1122_3344 })
            .unwrap()
            .interrupt_requested()
    );
}
