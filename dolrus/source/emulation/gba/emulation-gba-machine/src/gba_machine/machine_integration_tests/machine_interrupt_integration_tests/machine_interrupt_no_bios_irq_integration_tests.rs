use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET};

use super::super::super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::super::machine_test_support::{initialize_arm7tdmi_instruction_execution, read_halfword, write_word};
use super::{GBA_HLE_IRQ_HANDLER_POINTER_ADDRESS, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS};
use crate::GbaMachine;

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
        GbaInterruptKind::Timer0.bit_mask()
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
    assert_eq!(read_halfword(&machine, GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS), 0);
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
fn no_bios_irq_return_refreshes_the_external_bios_window_prefetch_pattern_from_the_return_target() {
    const MAINLINE_INSTRUCTION_ADDRESS: u32 = 0x0200_0100;
    const HLE_IRQ_HANDLER_ADDRESS: u32 = 0x0300_0200;
    const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
    const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
    const ARM_OPCODE_MOV_R5_IMMEDIATE_0X05: u32 = 0xE3A0_5005;
    const ARM_OPCODE_NO_OPERATION: u32 = 0xE1A0_0000;
    const ARM_OPCODE_MOV_R6_IMMEDIATE_0X06: u32 = 0xE3A0_6006;
    const ARM_OPCODE_MOV_R7_IMMEDIATE_0X07: u32 = 0xE3A0_7007;
    const ARM_OPCODE_BRANCH_EXCHANGE_LINK_REGISTER: u32 = 0xE12F_FF1E;

    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS, ARM_OPCODE_MOV_R5_IMMEDIATE_0X05);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 4, ARM_OPCODE_NO_OPERATION);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 8, ARM_OPCODE_MOV_R6_IMMEDIATE_0X06);
    write_word(&mut machine, MAINLINE_INSTRUCTION_ADDRESS + 12, ARM_OPCODE_MOV_R7_IMMEDIATE_0X07);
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
            .load_cpu_visible_bios_value(0x0000_0BB0, Arm7tdmiMemoryAccessWidth::Word, false)
            .unwrap(),
        ARM_OPCODE_MOV_R7_IMMEDIATE_0X07
    );
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0BB0, Arm7tdmiMemoryAccessWidth::Halfword, false)
            .unwrap(),
        0x7007
    );
    assert_eq!(
        machine
            .memory_map
            .load_cpu_visible_bios_value(0x0000_0BB2, Arm7tdmiMemoryAccessWidth::Halfword, false)
            .unwrap(),
        0xE3A0
    );
}
