use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};
use emulation_gba_firmware::{GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD, GBA_FIRMWARE_HLE_IRQ_RETURN_PREFETCH_WORD};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET};
use emulation_gba_timers::GbaTimerId;

use super::super::super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::super::machine_test_support::{initialize_arm7tdmi_instruction_execution, read_halfword, read_word, write_halfword, write_word};
use super::{GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS};
use crate::GbaMachine;

#[test]
fn cached_decoded_hints_do_not_override_synthetic_no_bios_irq_handler_opcodes() {
    const CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS: u32 = 0x0300_004C;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS);
    initialize_arm7tdmi_instruction_execution(&mut machine, CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS);

    let cached_decoded_instruction_hint = machine
        .peek_cached_arm7tdmi_decoded_instruction_for_current_execution()
        .unwrap();
    let instruction_step = machine
        .execute_next_arm7tdmi_instruction_with_cached_decoded_instruction_hint(cached_decoded_instruction_hint)
        .unwrap();

    assert_eq!(instruction_step.instruction_address(), CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS);
    assert_eq!(instruction_step.opcode_bits(), ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
}

#[test]
fn pending_irqs_without_a_loaded_bios_dispatch_through_the_hle_irq_trampoline_handler_pointer() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R4_IMMEDIATE_0X44: u32 = 0xE3A0_4044;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_MOV_R6_IMMEDIATE_0X06: u32 = 0xE3A0_6006;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, ARM_OPCODE_MOV_R6_IMMEDIATE_0X06);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_MOV_R4_IMMEDIATE_0X44);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 4, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x1111_1111)?;
            register_file.write_register(1, 0x2222_2222)?;
            register_file.write_register(2, 0x3333_3333)?;
            register_file.write_register(3, 0x4444_4444)?;
            register_file.write_register(4, 0x0000_0000)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();

    let first_mainline_step_outcome = machine.step(1).unwrap();

    assert_eq!(first_mainline_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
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

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut execution_history = Vec::new();
    let mut returned_to_mainline = false;
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            machine
                .arm7tdmi_register_file()
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            machine.arm7tdmi_register_file().read_register(4).unwrap(),
            machine.arm7tdmi_register_file().read_register(6).unwrap(),
        ));
        if step_outcome.executed_arm7tdmi_instruction_count() == 0 {
            continue;
        }
        if machine.arm7tdmi_register_file().read_register(6).unwrap() == 6 {
            returned_to_mainline = true;
            break;
        }
    }

    assert!(returned_to_mainline, "execution history: {execution_history:?}");
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1111_1111);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x2222_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x3333_3333);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x4444_4444);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x0000_0044);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        MAINLINE_INSTRUCTION_ADDRESS + 20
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
fn pending_irqs_without_a_loaded_bios_can_return_through_the_blank_canonical_iwram_irq_handler_window() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS: u32 = 0x0300_004C;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_MOV_R6_IMMEDIATE_0X06: u32 = 0xE3A0_6006;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, ARM_OPCODE_MOV_R6_IMMEDIATE_0X06);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();

    let first_mainline_step_outcome = machine.step(1).unwrap();

    assert_eq!(first_mainline_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(read_word(&machine, CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS), 0x0000_0000);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0020
    );

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut returned_to_mainline = false;
    let mut execution_history = Vec::new();
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        let program_counter = machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap();
        let privilege_mode = machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap();
        let register_4_value = machine.arm7tdmi_register_file().read_register(4).unwrap();
        let register_6_value = machine.arm7tdmi_register_file().read_register(6).unwrap();
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            program_counter,
            privilege_mode,
            register_4_value,
            register_6_value,
        ));

        if step_outcome.executed_arm7tdmi_instruction_count() == 0 {
            continue;
        }
        if privilege_mode == ArmPrivilegeMode::System && register_6_value == 6 {
            returned_to_mainline = true;
            break;
        }
    }

    assert!(returned_to_mainline, "execution history: {execution_history:?}");
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        MAINLINE_INSTRUCTION_ADDRESS + 20
    );
    assert_eq!(read_word(&machine, CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS), 0x0000_0000);
}

#[test]
fn pending_irqs_without_a_loaded_bios_can_execute_a_synthetic_callback_thunk_through_the_blank_canonical_iwram_irq_handler_window() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS: u32 = 0x0300_004C;
    const SHARED_CALLBACK_POINTER_ADDRESS: u32 = 0x0300_0C78;
    const SYNTHETIC_CALLBACK_ADDRESS: u32 = 0x0300_0240;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_MOV_R6_IMMEDIATE_0X06: u32 = 0xE3A0_6006;
    const ARM_OPCODE_MOV_R4_IMMEDIATE_0X44: u32 = 0xE3A0_4044;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, ARM_OPCODE_MOV_R6_IMMEDIATE_0X06);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, SHARED_CALLBACK_POINTER_ADDRESS, SYNTHETIC_CALLBACK_ADDRESS);
    write_word(&mut machine, SYNTHETIC_CALLBACK_ADDRESS, ARM_OPCODE_MOV_R4_IMMEDIATE_0X44);
    write_word(&mut machine, SYNTHETIC_CALLBACK_ADDRESS + 4, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();

    let first_mainline_step_outcome = machine.step(1).unwrap();

    assert_eq!(first_mainline_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(read_word(&machine, CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS), 0x0000_0000);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0020
    );

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut returned_to_mainline = false;
    let mut execution_history = Vec::new();
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        let program_counter = machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap();
        let privilege_mode = machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap();
        let register_4_value = machine.arm7tdmi_register_file().read_register(4).unwrap();
        let register_6_value = machine.arm7tdmi_register_file().read_register(6).unwrap();
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            program_counter,
            privilege_mode,
            register_4_value,
            register_6_value,
        ));

        if step_outcome.executed_arm7tdmi_instruction_count() == 0 {
            continue;
        }
        if privilege_mode == ArmPrivilegeMode::System && register_6_value == 6 {
            returned_to_mainline = true;
            break;
        }
    }

    assert!(returned_to_mainline, "execution history: {execution_history:?}");
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x0000_0044);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        MAINLINE_INSTRUCTION_ADDRESS + 20
    );
    assert_eq!(read_word(&machine, CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS), 0x0000_0000);
}

#[test]
fn pending_irqs_without_a_loaded_bios_can_execute_a_thumb_callback_through_the_blank_canonical_iwram_irq_handler_window() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS: u32 = 0x0300_004C;
    const SHARED_CALLBACK_POINTER_ADDRESS: u32 = 0x0300_0C78;
    const SYNTHETIC_CALLBACK_ADDRESS: u32 = 0x0300_0240;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_MOV_R6_IMMEDIATE_0X06: u32 = 0xE3A0_6006;
    const THUMB_OPCODE_MOVS_R4_IMMEDIATE_0X44: u16 = 0x2444;
    const THUMB_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u16 = 0x4770;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, ARM_OPCODE_MOV_R6_IMMEDIATE_0X06);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, SHARED_CALLBACK_POINTER_ADDRESS, SYNTHETIC_CALLBACK_ADDRESS | 1);
    write_halfword(&mut machine, SYNTHETIC_CALLBACK_ADDRESS, THUMB_OPCODE_MOVS_R4_IMMEDIATE_0X44);
    write_halfword(&mut machine, SYNTHETIC_CALLBACK_ADDRESS + 2, THUMB_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();

    let first_mainline_step_outcome = machine.step(1).unwrap();

    assert_eq!(first_mainline_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(read_word(&machine, CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS), 0x0000_0000);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0020
    );

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut returned_to_mainline = false;
    let mut execution_history = Vec::new();
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        let program_counter = machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap();
        let privilege_mode = machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap();
        let execution_mode = machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode();
        let register_4_value = machine.arm7tdmi_register_file().read_register(4).unwrap();
        let register_6_value = machine.arm7tdmi_register_file().read_register(6).unwrap();
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            program_counter,
            privilege_mode,
            execution_mode,
            register_4_value,
            register_6_value,
        ));

        if step_outcome.executed_arm7tdmi_instruction_count() == 0 {
            continue;
        }
        if privilege_mode == ArmPrivilegeMode::System && register_6_value == 6 {
            returned_to_mainline = true;
            break;
        }
    }

    assert!(returned_to_mainline, "execution history: {execution_history:?}");
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x0000_0044);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        MAINLINE_INSTRUCTION_ADDRESS + 20
    );
    assert_eq!(read_word(&machine, CANONICAL_IWRAM_IRQ_HANDLER_ADDRESS), 0x0000_0000);
}

#[test]
fn servicing_pending_irqs_without_a_loaded_bios_records_the_acknowledged_irq_bits_for_intr_wait() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::VBlank.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::VBlank.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let step_outcome = machine.step(1).unwrap();

    assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS),
        GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::VBlank.bit_mask()
    );
}

#[test]
fn servicing_pending_irqs_without_a_loaded_bios_records_acknowledge_flag_writes_in_execution_diagnostics() {
    let mut machine = GbaMachine::new().unwrap();

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let _step_outcome = machine.step(1).unwrap();

    let formatted_history = machine
        .arm7tdmi_execution_diagnostics
        .format_recent_work_ram_writes_for_error();

    assert!(formatted_history.contains("Machine no-BIOS IRQ acknowledge flags update: store16 0x03FFFFF8 (iwram=0x03007FF8) <- 0x00000008"));
}

#[test]
fn no_bios_intr_wait_consumes_acknowledged_irq_bits_after_the_hle_trampoline_returns_to_mainline() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_NO_OPERATION: u32 = 0xE1A0_0000;
    const ARM_OPCODE_INTR_WAIT: u32 = 0xEF00_0004;
    const ARM_OPCODE_MOV_R6_IMMEDIATE_0X06: u32 = 0xE3A0_6006;
    const ARM_OPCODE_MOV_R4_IMMEDIATE_0X44: u32 = 0xE3A0_4044;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 4, ARM_OPCODE_NO_OPERATION);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, ARM_OPCODE_INTR_WAIT);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 12, ARM_OPCODE_MOV_R6_IMMEDIATE_0X06);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_MOV_R4_IMMEDIATE_0X44);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 4, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    write_halfword(&mut machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS, GbaInterruptKind::Keypad.bit_mask());
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, u32::from(GbaInterruptKind::Timer0.bit_mask()))?;
            register_file.write_register(4, 0)?;
            register_file.write_register(6, 0)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();

    let first_mainline_step_outcome = machine.step(1).unwrap();

    assert_eq!(first_mainline_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS),
        GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::Keypad.bit_mask()
    );

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut returned_through_intr_wait = false;
    let mut execution_history = Vec::new();
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        let program_counter = machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap();
        let register_4_value = machine.arm7tdmi_register_file().read_register(4).unwrap();
        let register_6_value = machine.arm7tdmi_register_file().read_register(6).unwrap();
        let low_power_state = machine.arm7tdmi_low_power_state;
        let acknowledge_flags = read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS);
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            program_counter,
            register_4_value,
            register_6_value,
            low_power_state,
            acknowledge_flags,
        ));

        if step_outcome.executed_arm7tdmi_instruction_count() == 0 {
            continue;
        }
        assert_eq!(low_power_state, None, "execution history: {execution_history:?}");
        if register_6_value == 6 {
            returned_through_intr_wait = true;
            break;
        }
    }

    assert!(returned_through_intr_wait, "execution history: {execution_history:?}");
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x44);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(
        read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS),
        GbaInterruptKind::Keypad.bit_mask()
    );
}

#[test]
fn no_bios_intr_wait_return_survives_hle_software_interrupts_inside_the_irq_handler() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const THUMB_OPCODE_MOVS_R5_IMMEDIATE_0X05: u16 = 0x2505;
    const THUMB_OPCODE_NO_OPERATION: u16 = 0x46C0;
    const THUMB_OPCODE_INTR_WAIT: u16 = 0xDF04;
    const THUMB_OPCODE_MOVS_R6_IMMEDIATE_0X06: u16 = 0x2606;
    const ARM_OPCODE_MOV_R2_IMMEDIATE_0X00: u32 = 0xE3A0_2000;
    const ARM_OPCODE_CPU_FAST_SET: u32 = 0xEF00_000C;
    const ARM_OPCODE_MOV_R4_IMMEDIATE_0X44: u32 = 0xE3A0_4044;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, THUMB_OPCODE_MOVS_R5_IMMEDIATE_0X05);
    write_halfword(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 2, THUMB_OPCODE_NO_OPERATION);
    write_halfword(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 4, THUMB_OPCODE_INTR_WAIT);
    write_halfword(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 6, THUMB_OPCODE_MOVS_R6_IMMEDIATE_0X06);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_MOV_R2_IMMEDIATE_0X00);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 4, ARM_OPCODE_CPU_FAST_SET);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 8, ARM_OPCODE_MOV_R4_IMMEDIATE_0X44);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 12, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, u32::from(GbaInterruptKind::Timer0.bit_mask()))?;
            register_file.write_register(2, 0)?;
            register_file.write_register(4, 0)?;
            register_file.write_register(5, 0)?;
            register_file.write_register(6, 0)?;
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, MAINLINE_INSTRUCTION_ADDRESS + 4)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();

    let mut reached_intr_wait = false;
    for _step_index in 0..128 {
        machine.step(1).unwrap();
        if machine.arm7tdmi_low_power_state == Some(GbaMachineArm7tdmiLowPowerState::Halt)
            && machine.pending_no_bios_intr_wait_interrupt_mask == Some(GbaInterruptKind::Timer0.bit_mask())
        {
            reached_intr_wait = true;
            break;
        }
    }
    assert!(reached_intr_wait);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let irq_entry_step_outcome = machine.step(1).unwrap();
    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut returned_to_mainline = false;
    let mut execution_history = Vec::new();
    for _step_index in 0..512 {
        let step_outcome = machine.step(1).unwrap();
        let program_counter = machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap();
        let register_4_value = machine.arm7tdmi_register_file().read_register(4).unwrap();
        let register_6_value = machine.arm7tdmi_register_file().read_register(6).unwrap();
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            program_counter,
            register_4_value,
            register_6_value,
            machine.arm7tdmi_low_power_state,
            machine.pending_no_bios_intr_wait_interrupt_mask,
        ));

        assert_ne!(program_counter.wrapping_sub(8), 0x0000_01A4, "execution history: {execution_history:?}");
        if register_6_value == 6 {
            returned_to_mainline = true;
            break;
        }
    }

    assert!(returned_to_mainline, "execution history: {execution_history:?}");
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x44);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
}

#[test]
fn no_bios_vblank_intr_wait_reenters_halt_after_an_unrequested_irq_handler_return() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_NO_OPERATION: u32 = 0xE1A0_0000;
    const ARM_OPCODE_VBLANK_INTR_WAIT: u32 = 0xEF00_0005;
    const ARM_OPCODE_MOV_R6_IMMEDIATE_0X06: u32 = 0xE3A0_6006;
    const ARM_OPCODE_MOV_R4_IMMEDIATE_0X44: u32 = 0xE3A0_4044;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 4, ARM_OPCODE_NO_OPERATION);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, ARM_OPCODE_VBLANK_INTR_WAIT);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 12, ARM_OPCODE_MOV_R6_IMMEDIATE_0X06);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_MOV_R4_IMMEDIATE_0X44);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 4, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0)?;
            register_file.write_register(5, 0)?;
            register_file.write_register(6, 0)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::VBlank.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();

    let mut reached_vblank_intr_wait = false;
    let mut initial_execution_history = Vec::new();
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        initial_execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            machine
                .arm7tdmi_register_file()
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            machine.arm7tdmi_low_power_state,
            machine.pending_no_bios_intr_wait_interrupt_mask,
            machine.arm7tdmi_register_file().read_register(5).unwrap(),
            machine.arm7tdmi_register_file().read_register(6).unwrap(),
        ));

        if machine.arm7tdmi_low_power_state == Some(GbaMachineArm7tdmiLowPowerState::Halt)
            && machine.pending_no_bios_intr_wait_interrupt_mask == Some(GbaInterruptKind::VBlank.bit_mask())
        {
            reached_vblank_intr_wait = true;
            break;
        }
    }

    assert!(reached_vblank_intr_wait, "initial execution history: {initial_execution_history:?}");
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, Some(GbaInterruptKind::VBlank.bit_mask()));

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let wrong_irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(wrong_irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut reentered_halt = false;
    let mut wrong_irq_history = Vec::new();
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        let privilege_mode = machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap();
        let register_4_value = machine.arm7tdmi_register_file().read_register(4).unwrap();
        let register_6_value = machine.arm7tdmi_register_file().read_register(6).unwrap();
        wrong_irq_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            privilege_mode,
            machine.arm7tdmi_low_power_state,
            machine.pending_no_bios_intr_wait_interrupt_mask,
            register_4_value,
            register_6_value,
        ));

        if privilege_mode != ArmPrivilegeMode::Irq && machine.arm7tdmi_low_power_state == Some(GbaMachineArm7tdmiLowPowerState::Halt) {
            reentered_halt = true;
            break;
        }
    }

    assert!(reentered_halt, "wrong IRQ history: {wrong_irq_history:?}");
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x44);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, Some(GbaInterruptKind::VBlank.bit_mask()));
    assert_eq!(
        read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS),
        GbaInterruptKind::Timer0.bit_mask()
    );
}

#[test]
fn no_bios_vblank_intr_wait_rearms_irq_delivery_when_requested_irq_is_pending_after_wrong_irq_return() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_NO_OPERATION: u32 = 0xE1A0_0000;
    const ARM_OPCODE_VBLANK_INTR_WAIT: u32 = 0xEF00_0005;
    const ARM_OPCODE_MOV_R6_IMMEDIATE_0X06: u32 = 0xE3A0_6006;
    const ARM_OPCODE_MOV_R4_IMMEDIATE_0X44: u32 = 0xE3A0_4044;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 4, ARM_OPCODE_NO_OPERATION);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, ARM_OPCODE_VBLANK_INTR_WAIT);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 12, ARM_OPCODE_MOV_R6_IMMEDIATE_0X06);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_MOV_R4_IMMEDIATE_0X44);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 4, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0)?;
            register_file.write_register(5, 0)?;
            register_file.write_register(6, 0)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::VBlank.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();

    let mut reached_vblank_intr_wait = false;
    for _step_index in 0..128 {
        machine.step(1).unwrap();
        if machine.arm7tdmi_low_power_state == Some(GbaMachineArm7tdmiLowPowerState::Halt)
            && machine.pending_no_bios_intr_wait_interrupt_mask == Some(GbaInterruptKind::VBlank.bit_mask())
        {
            reached_vblank_intr_wait = true;
            break;
        }
    }
    assert!(reached_vblank_intr_wait);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 0);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let wrong_irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(wrong_irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.request_interrupts(GbaInterruptKind::VBlank.bit_mask());
            Ok(())
        })
        .unwrap();

    let mut completed_intr_wait = false;
    let mut execution_history = Vec::new();
    for _step_index in 0..512 {
        let step_outcome = machine.step(1).unwrap();
        let privilege_mode = machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap();
        let register_4_value = machine.arm7tdmi_register_file().read_register(4).unwrap();
        let register_6_value = machine.arm7tdmi_register_file().read_register(6).unwrap();
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            privilege_mode,
            machine.arm7tdmi_low_power_state,
            machine.pending_no_bios_intr_wait_interrupt_mask,
            machine.arm7tdmi_irq_entry_delay_remaining_cycles,
            register_4_value,
            register_6_value,
        ));

        if machine.arm7tdmi_low_power_state.is_none() && machine.pending_no_bios_intr_wait_interrupt_mask.is_none() {
            completed_intr_wait = true;
            break;
        }
    }

    assert!(completed_intr_wait, "execution history: {execution_history:?}");
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 0x44);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, None);
}

#[test]
fn no_bios_intr_wait_does_not_treat_handler_system_mode_callback_as_irq_return() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_VBLANK_INTR_WAIT: u32 = 0xEF00_0005;
    const ARM_OPCODE_MRS_R3_CPSR: u32 = 0xE10F_3000;
    const ARM_OPCODE_BIC_R3_MODE_AND_IRQ_BITS: u32 = 0xE3C3_30DF;
    const ARM_OPCODE_ORR_R3_SYSTEM_MODE: u32 = 0xE383_301F;
    const ARM_OPCODE_MSR_CPSR_CONTROL_R3: u32 = 0xE129_F003;
    const ARM_OPCODE_MOV_R4_IMMEDIATE_0X44: u32 = 0xE3A0_4044;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_VBLANK_INTR_WAIT);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_MRS_R3_CPSR);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 4, ARM_OPCODE_BIC_R3_MODE_AND_IRQ_BITS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 8, ARM_OPCODE_ORR_R3_SYSTEM_MODE);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 12, ARM_OPCODE_MSR_CPSR_CONTROL_R3);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 16, ARM_OPCODE_MOV_R4_IMMEDIATE_0X44);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::VBlank.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            Ok(())
        })
        .unwrap();

    let mut reached_vblank_intr_wait = false;
    for _step_index in 0..128 {
        machine.step(1).unwrap();
        if machine.arm7tdmi_low_power_state == Some(GbaMachineArm7tdmiLowPowerState::Halt)
            && machine.pending_no_bios_intr_wait_interrupt_mask == Some(GbaInterruptKind::VBlank.bit_mask())
        {
            reached_vblank_intr_wait = true;
            break;
        }
    }
    assert!(reached_vblank_intr_wait);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let mut reached_system_callback_body = false;
    let mut execution_history = Vec::new();
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        let privilege_mode = machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap();
        let register_4_value = machine.arm7tdmi_register_file().read_register(4).unwrap();
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            privilege_mode,
            machine.arm7tdmi_low_power_state,
            machine.pending_no_bios_intr_wait_interrupt_mask,
            register_4_value,
        ));

        if privilege_mode == ArmPrivilegeMode::System && register_4_value == 0x44 {
            reached_system_callback_body = true;
            break;
        }
    }

    assert!(reached_system_callback_body, "execution history: {execution_history:?}");
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.pending_no_bios_intr_wait_interrupt_mask, Some(GbaInterruptKind::VBlank.bit_mask()));
    assert_eq!(
        read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS),
        GbaInterruptKind::Timer0.bit_mask()
    );
}

#[test]
fn no_bios_irq_dispatch_does_not_reenter_while_handler_runs_in_system_mode() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_NO_OPERATION: u32 = 0xE1A0_0000;
    const ARM_OPCODE_MRS_R3_CPSR: u32 = 0xE10F_3000;
    const ARM_OPCODE_BIC_R3_MODE_AND_IRQ_BITS: u32 = 0xE3C3_30DF;
    const ARM_OPCODE_ORR_R3_SYSTEM_MODE: u32 = 0xE383_301F;
    const ARM_OPCODE_MSR_CPSR_CONTROL_R3: u32 = 0xE129_F003;
    const ARM_OPCODE_MOV_R4_IMMEDIATE_0X44: u32 = 0xE3A0_4044;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X55: u32 = 0xE3A0_5055;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_NO_OPERATION);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_MRS_R3_CPSR);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 4, ARM_OPCODE_BIC_R3_MODE_AND_IRQ_BITS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 8, ARM_OPCODE_ORR_R3_SYSTEM_MODE);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 12, ARM_OPCODE_MSR_CPSR_CONTROL_R3);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 16, ARM_OPCODE_MOV_R4_IMMEDIATE_0X44);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 20, ARM_OPCODE_MOV_R5_IMMEDIATE_0X55);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, 0)?;
            register_file.write_register(5, 0)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(
                u32::from(GBA_IO_REGISTER_IE_OFFSET),
                GbaInterruptKind::Timer0.bit_mask() | GbaInterruptKind::VBlank.bit_mask(),
            )?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let mut reached_system_handler_body = false;
    let mut execution_history = Vec::new();
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        let privilege_mode = machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap();
        let register_4_value = machine.arm7tdmi_register_file().read_register(4).unwrap();
        execution_history.push((step_outcome.executed_arm7tdmi_instruction_count(), privilege_mode, register_4_value));

        if privilege_mode == ArmPrivilegeMode::System && register_4_value == 0x44 {
            reached_system_handler_body = true;
            break;
        }
    }

    assert!(reached_system_handler_body, "execution history: {execution_history:?}");

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::VBlank.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let next_handler_step_outcome = machine.step(1).unwrap();

    assert_eq!(next_handler_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 0x55);
    assert_eq!(
        read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS),
        GbaInterruptKind::Timer0.bit_mask()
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
fn no_bios_irq_dispatch_refreshes_the_external_bios_window_to_the_official_irq_handler_pattern() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_NO_OPERATION: u32 = 0xE1A0_0000;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 4, ARM_OPCODE_NO_OPERATION);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_NO_OPERATION);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 4, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();

    let first_mainline_step_outcome = machine.step(1).unwrap();

    assert_eq!(first_mainline_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut reached_user_irq_handler = false;
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        if step_outcome.executed_arm7tdmi_instruction_count() == 0 {
            continue;
        }

        if machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap()
            == ArmPrivilegeMode::Irq
            && machine
                .arm7tdmi_register_file()
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap()
                == HLE_IRQ_HANDLER_ADDRESS + 8
        {
            reached_user_irq_handler = true;
            break;
        }
    }

    assert!(reached_user_irq_handler);
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0014, Arm7tdmiMemoryAccessWidth::Word, false)
            .unwrap(),
        GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD
    );
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0014, Arm7tdmiMemoryAccessWidth::Halfword, false)
            .unwrap(),
        0xF004
    );
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0016, Arm7tdmiMemoryAccessWidth::Halfword, false)
            .unwrap(),
        0xE25E
    );
}

#[test]
fn no_bios_irq_dispatch_reaches_the_real_handler_pointer_while_the_external_bios_window_shows_the_prefetched_irq_word() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0240;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_NO_OPERATION: u32 = 0xE1A0_0000;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 4, ARM_OPCODE_NO_OPERATION);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_NO_OPERATION);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 4, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();

    let first_mainline_step_outcome = machine.step(1).unwrap();

    assert_eq!(first_mainline_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut execution_history = Vec::new();
    let mut reached_user_irq_handler = false;
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        let program_counter = machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap();
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            program_counter,
            machine
                .arm7tdmi_register_file()
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
        ));

        if step_outcome.executed_arm7tdmi_instruction_count() == 0 {
            continue;
        }

        assert_ne!(program_counter, 0xE591_0008, "execution history: {execution_history:?}");
        if machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap()
            == ArmPrivilegeMode::Irq
            && program_counter == HLE_IRQ_HANDLER_ADDRESS + 8
        {
            reached_user_irq_handler = true;
            break;
        }
    }

    assert!(reached_user_irq_handler, "execution history: {execution_history:?}");
    assert_eq!(read_word(&machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS), HLE_IRQ_HANDLER_ADDRESS);
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0014, Arm7tdmiMemoryAccessWidth::Word, false)
            .unwrap(),
        GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD
    );
}

#[test]
fn no_bios_hle_irq_trampoline_does_not_dispatch_when_reached_outside_irq_mode() {
    const HLE_IRQ_VECTOR_ADDRESS: u32 = 0x0000_0018;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const ARM_OPCODE_MRS_R0_SPSR: u32 = 0xE14F_0000;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_MRS_R0_SPSR);
    initialize_arm7tdmi_instruction_execution(&mut machine, HLE_IRQ_VECTOR_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            register_file.write_register(0, 0x1234_5678)
        })
        .unwrap();

    let step_outcome = machine.step(1).unwrap();

    assert_eq!(step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x1234_5678);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        HLE_IRQ_VECTOR_ADDRESS + 12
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
fn no_bios_irq_return_refreshes_the_external_bios_window_to_the_official_post_irq_pattern() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_NO_OPERATION: u32 = 0xE1A0_0000;
    const ARM_OPCODE_MOV_R6_IMMEDIATE_0X06: u32 = 0xE3A0_6006;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 4, ARM_OPCODE_NO_OPERATION);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, ARM_OPCODE_MOV_R6_IMMEDIATE_0X06);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();

    let first_mainline_step_outcome = machine.step(1).unwrap();

    assert_eq!(first_mainline_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut returned_to_mainline = false;
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        if step_outcome.executed_arm7tdmi_instruction_count() == 0 {
            continue;
        }

        if machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap()
            == ArmPrivilegeMode::System
            && machine
                .arm7tdmi_register_file()
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap()
                == MAINLINE_INSTRUCTION_ADDRESS + 16
        {
            returned_to_mainline = true;
            break;
        }
    }

    assert!(returned_to_mainline);
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0014, Arm7tdmiMemoryAccessWidth::Word, false)
            .unwrap(),
        GBA_FIRMWARE_HLE_IRQ_RETURN_PREFETCH_WORD
    );
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0014, Arm7tdmiMemoryAccessWidth::Halfword, false)
            .unwrap(),
        0xC002
    );
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0016, Arm7tdmiMemoryAccessWidth::Halfword, false)
            .unwrap(),
        0xE55E
    );
}

#[test]
fn no_bios_irq_return_resumes_four_sequential_mainline_arm_instructions_without_reusing_the_bios_return_prefetch_word() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_MOV_R7_IMMEDIATE_0X07: u32 = 0xE3A0_7007;
    const ARM_OPCODE_MOV_R8_IMMEDIATE_0X08: u32 = 0xE3A0_8008;
    const ARM_OPCODE_MOV_R9_IMMEDIATE_0X09: u32 = 0xE3A0_9009;
    const ARM_OPCODE_MOV_R10_IMMEDIATE_0X0A: u32 = 0xE3A0_A00A;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, ARM_OPCODE_MOV_R7_IMMEDIATE_0X07);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 12, ARM_OPCODE_MOV_R8_IMMEDIATE_0X08);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 16, ARM_OPCODE_MOV_R9_IMMEDIATE_0X09);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 20, ARM_OPCODE_MOV_R10_IMMEDIATE_0X0A);
    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();

    let first_mainline_step_outcome = machine.step(1).unwrap();

    assert_eq!(first_mainline_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();
    machine.arm7tdmi_irq_entry_delay_remaining_cycles = Some(0);

    let irq_entry_step_outcome = machine.step(1).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GbaInterruptKind::Timer0.bit_mask())?;
            Ok(())
        })
        .unwrap();

    let mut resumed_mainline_snapshots = Vec::new();
    let mut execution_history = Vec::new();
    for _step_index in 0..128 {
        let step_outcome = machine.step(1).unwrap();
        let program_counter = machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap();
        let privilege_mode = machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap();
        let register_7_value = machine.arm7tdmi_register_file().read_register(7).unwrap();
        let register_8_value = machine.arm7tdmi_register_file().read_register(8).unwrap();
        let register_9_value = machine.arm7tdmi_register_file().read_register(9).unwrap();
        let register_10_value = machine.arm7tdmi_register_file().read_register(10).unwrap();
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            program_counter,
            privilege_mode,
            register_7_value,
            register_8_value,
            register_9_value,
            register_10_value,
        ));

        if step_outcome.executed_arm7tdmi_instruction_count() == 0 || privilege_mode != ArmPrivilegeMode::System {
            continue;
        }

        resumed_mainline_snapshots.push((program_counter, register_7_value, register_8_value, register_9_value, register_10_value));
        if resumed_mainline_snapshots.len() == 5 {
            break;
        }
    }

    assert_eq!(resumed_mainline_snapshots.len(), 5, "execution history: {execution_history:?}");
    assert_eq!(
        resumed_mainline_snapshots,
        vec![
            (MAINLINE_INSTRUCTION_ADDRESS + 12, 0x0000_0000, 0x0000_0000, 0x0000_0000, 0x0000_0000),
            (MAINLINE_INSTRUCTION_ADDRESS + 16, 0x0000_0000, 0x0000_0000, 0x0000_0000, 0x0000_0000),
            (MAINLINE_INSTRUCTION_ADDRESS + 20, 0x0000_0007, 0x0000_0000, 0x0000_0000, 0x0000_0000),
            (MAINLINE_INSTRUCTION_ADDRESS + 24, 0x0000_0007, 0x0000_0008, 0x0000_0000, 0x0000_0000),
            (MAINLINE_INSTRUCTION_ADDRESS + 28, 0x0000_0007, 0x0000_0008, 0x0000_0009, 0x0000_0000),
        ],
        "execution history: {execution_history:?}"
    );
}

#[test]
fn timer1_irq_without_a_loaded_bios_can_flip_a_user_flag_and_release_mainline_polling() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const FLAG_BYTE_ADDRESS: u32 = 0x0300_38EC;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const THUMB_OPCODE_LDR_R0_FLAG_ADDRESS: u16 = 0x4802;
    const THUMB_OPCODE_LDRB_R1_R0: u16 = 0x7801;
    const THUMB_OPCODE_CMP_R1_IMMEDIATE_0: u16 = 0x2900;
    const THUMB_OPCODE_BEQ_LOOP_START: u16 = 0xD0FB;
    const THUMB_OPCODE_MOV_R2_IMMEDIATE_0X62: u16 = 0x2262;
    const THUMB_OPCODE_BRANCH_TO_SELF: u16 = 0xE7FE;
    const ARM_OPCODE_LDR_R0_FLAG_ADDRESS: u32 = 0xE59F_0014;
    const ARM_OPCODE_MOV_R1_IMMEDIATE_0X01: u32 = 0xE3A0_1001;
    const ARM_OPCODE_STRB_R1_R0: u32 = 0xE5C0_1000;
    const ARM_OPCODE_MOV_R1_IMMEDIATE_0X10: u32 = 0xE3A0_1010;
    const ARM_OPCODE_LDR_R0_IF_ADDRESS: u32 = 0xE59F_0008;
    const ARM_OPCODE_STRH_R1_R0: u32 = 0xE1C0_10B0;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_halfword(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, THUMB_OPCODE_LDR_R0_FLAG_ADDRESS);
    write_halfword(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 2, THUMB_OPCODE_LDRB_R1_R0);
    write_halfword(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 4, THUMB_OPCODE_CMP_R1_IMMEDIATE_0);
    write_halfword(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 6, THUMB_OPCODE_BEQ_LOOP_START);
    write_halfword(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, THUMB_OPCODE_MOV_R2_IMMEDIATE_0X62);
    write_halfword(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 10, THUMB_OPCODE_BRANCH_TO_SELF);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 12, FLAG_BYTE_ADDRESS);

    write_word(&mut machine, GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, HLE_IRQ_HANDLER_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS, ARM_OPCODE_LDR_R0_FLAG_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 4, ARM_OPCODE_MOV_R1_IMMEDIATE_0X01);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 8, ARM_OPCODE_STRB_R1_R0);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 12, ARM_OPCODE_MOV_R1_IMMEDIATE_0X10);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 16, ARM_OPCODE_LDR_R0_IF_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 20, ARM_OPCODE_STRH_R1_R0);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 24, ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 28, FLAG_BYTE_ADDRESS);
    write_word(&mut machine, HLE_IRQ_HANDLER_ADDRESS + 32, 0x0400_0202);

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0)?;
            register_file.write_register(2, 0)?;
            register_file.write_register(13, GBA_SYSTEM_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(13, GBA_IRQ_STACK_POINTER)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)
        })
        .unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, MAINLINE_INSTRUCTION_ADDRESS);

    // Keep the timer periodic, but avoid re-firing every couple of machine cycles while the
    // synthetic no-BIOS handler is still unwinding back to Thumb mainline.
    machine
        .timer_controller
        .write_reload(GbaTimerId::Timer1, 0xFFFF);
    {
        let timer_controller = &mut machine.timer_controller;
        let memory_map = &mut machine.memory_map;
        memory_map
            .with_io_register_bank_mut(|register_bank| {
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), GbaInterruptKind::Timer1.bit_mask())?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 1)?;
                timer_controller.write_control(register_bank, GbaTimerId::Timer1, 0x00C1)
            })
            .unwrap();
    }

    let mut reached_completion = false;
    let mut execution_history = Vec::new();
    for _step_index in 0..512 {
        let step_outcome = machine.step(1).unwrap();
        execution_history.push((
            step_outcome.executed_arm7tdmi_instruction_count(),
            machine
                .arm7tdmi_register_file()
                .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
                .unwrap(),
            machine
                .arm7tdmi_register_file()
                .program_status_register()
                .try_privilege_mode()
                .unwrap(),
            machine.arm7tdmi_register_file().read_register(2).unwrap(),
            machine.memory_map.read_u8(FLAG_BYTE_ADDRESS).unwrap(),
            read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS),
            read_halfword(&machine, 0x0400_0202),
        ));

        if machine.arm7tdmi_register_file().read_register(2).unwrap() == 0x62 {
            reached_completion = true;
            break;
        }
    }

    assert!(reached_completion, "execution history: {execution_history:?}");
    assert_eq!(machine.memory_map.read_u8(FLAG_BYTE_ADDRESS).unwrap(), 0x01);
    assert_eq!(read_halfword(&machine, 0x0400_0202), 0x0000);
    assert_eq!(
        read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS) & GbaInterruptKind::Timer1.bit_mask(),
        GbaInterruptKind::Timer1.bit_mask()
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x62);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
}
