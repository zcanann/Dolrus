use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_HALTCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET};

use super::super::super::{GbaMachine, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState};
use super::super::machine_test_support::{GBA_IO_START_ADDRESS, initialize_arm7tdmi_instruction_execution};
use super::machine_system_control_test_support::{
    ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, ARM_OPCODE_MOV_R2_IMMEDIATE_0X33, ARM_OPCODE_STRB_R0_TO_R1, CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES,
    CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT, GBA_BIOS_BYTE_COUNT, GBA_BIOS_SYSTEM_CONTROL_REQUEST_INSTRUCTION_ADDRESS, GBA_IRQ_VECTOR_ADDRESS,
    arm_configured_game_pak_interrupt, arm_timer0_interrupt,
    assert_halted_machine_resumes_mainline_execution_when_serviceable_irq_loses_serviceability_mid_countdown,
    assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown,
    assert_halted_machine_stays_in_low_power_when_serviceable_irq_loses_ie_mid_countdown, assert_pending_interrupt_state_when_ime_is_clear,
    build_bios_halt_request_machine, clear_master_interrupt_enable,
};

#[test]
fn halted_machine_resumes_mainline_execution_when_an_enabled_interrupt_is_pending_but_ime_is_clear() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X11.to_le_bytes());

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
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())
        })
        .unwrap();

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_000C
    );

    let halted_step_outcome = machine.step(8).unwrap();

    assert_eq!(halted_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    let resumed_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0);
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
}

#[test]
fn halted_machine_enters_the_irq_vector_when_a_pending_interrupt_is_serviceable() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X33.to_le_bytes());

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
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
        })
        .unwrap();

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0);

    let irq_entry_step_outcome = machine.step(6).unwrap();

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
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0000_000C
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0024
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
}

#[test]
fn halted_machine_preserves_the_configured_game_pak_irq_delay_before_entering_the_irq_vector() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[GBA_IRQ_VECTOR_ADDRESS..GBA_IRQ_VECTOR_ADDRESS + 4].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X33.to_le_bytes());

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
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1)?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::GamePak.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)
        })
        .unwrap();

    let halt_request_step_outcome = machine.step(8).unwrap();

    assert_eq!(halt_request_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));

    machine
        .request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(CONFIGURED_GAME_PAK_ADDITIONAL_IRQ_DELAY_CYCLES)
        .unwrap();

    let delayed_halt_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_halt_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(
        machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        Some(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
    );

    let irq_entry_step_outcome = machine
        .step(CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1)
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

#[test]
fn halted_machine_resumes_mainline_execution_when_a_pending_timer_irq_loses_ime_during_the_delivery_countdown() {
    assert_halted_machine_resumes_mainline_execution_when_serviceable_irq_loses_serviceability_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Timer0.bit_mask(),
        6,
        arm_timer0_interrupt,
        clear_master_interrupt_enable,
        assert_pending_interrupt_state_when_ime_is_clear,
    );
}

#[test]
fn halted_machine_resumes_mainline_execution_when_a_pending_game_pak_irq_with_configured_delay_loses_ime_during_the_delivery_countdown() {
    assert_halted_machine_resumes_mainline_execution_when_serviceable_irq_loses_serviceability_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_configured_game_pak_interrupt,
        clear_master_interrupt_enable,
        assert_pending_interrupt_state_when_ime_is_clear,
    );
}

#[test]
fn halted_machine_stays_in_low_power_when_a_pending_timer_irq_loses_ie_during_the_delivery_countdown() {
    assert_halted_machine_stays_in_low_power_when_serviceable_irq_loses_ie_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Timer0.bit_mask(),
        6,
        arm_timer0_interrupt,
    );
}

#[test]
fn halted_machine_stays_in_low_power_when_a_pending_game_pak_irq_with_configured_delay_loses_ie_during_the_delivery_countdown() {
    assert_halted_machine_stays_in_low_power_when_serviceable_irq_loses_ie_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_configured_game_pak_interrupt,
    );
}

#[test]
fn halted_machine_stays_in_low_power_and_rearms_when_a_pending_timer_irq_loses_if_during_the_delivery_countdown() {
    assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Timer0.bit_mask(),
        GbaInterruptKind::Timer0.bit_mask(),
        6,
        arm_timer0_interrupt,
        arm_timer0_interrupt,
    );
}

#[test]
fn halted_machine_stays_in_low_power_and_rearms_when_a_pending_game_pak_irq_with_configured_delay_loses_if_during_the_delivery_countdown() {
    assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_configured_game_pak_interrupt,
        arm_configured_game_pak_interrupt,
    );
}

#[test]
fn halted_machine_stays_in_low_power_and_rearms_with_a_configured_game_pak_irq_when_a_pending_timer_irq_loses_if_during_the_delivery_countdown() {
    assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::Timer0.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask(),
        CONFIGURED_GAME_PAK_IRQ_DELAY_CYCLE_COUNT - 1,
        arm_timer0_interrupt,
        arm_configured_game_pak_interrupt,
    );
}

#[test]
fn halted_machine_stays_in_low_power_and_rearms_with_a_pending_timer_irq_when_a_pending_game_pak_irq_with_configured_delay_loses_if_during_the_delivery_countdown()
 {
    assert_halted_machine_stays_in_low_power_and_rearms_when_pending_irq_loses_if_mid_countdown(
        &mut build_bios_halt_request_machine(ARM_OPCODE_MOV_R2_IMMEDIATE_0X11, None),
        GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::Timer0.bit_mask(),
        6,
        arm_configured_game_pak_interrupt,
        arm_timer0_interrupt,
    );
}
