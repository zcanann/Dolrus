use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_REGISTER_HALTCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET};

use super::super::GbaMachine;
use super::machine_test_support::{
    GBA_IO_START_ADDRESS, initialize_arm7tdmi_instruction_execution, step_machine_until_executed_arm7tdmi_instruction_count, write_word,
};

const GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
const GBA_BIOS_HALT_REQUEST_INSTRUCTION_ADDRESS: u32 = 0x0000_0000;
const GBA_IRQ_VECTOR_ADDRESS: usize = 0x0000_0018;
const ARM_OPCODE_STRB_R0_TO_R1: u32 = 0xE5C1_0000;
const ARM_OPCODE_STRB_R0_TO_R2: u32 = 0xE5C2_0000;
const ARM_OPCODE_MOV_R2_IMMEDIATE_0X11: u32 = 0xE3A0_2011;
const ARM_OPCODE_MOV_R2_IMMEDIATE_0X33: u32 = 0xE3A0_2033;
const ARM_OPCODE_MOV_R3_IMMEDIATE_0X11: u32 = 0xE3A0_3011;

#[test]
fn halted_machine_resumes_mainline_execution_when_an_enabled_interrupt_is_pending_but_ime_is_clear() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X11.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, GBA_BIOS_HALT_REQUEST_INSTRUCTION_ADDRESS);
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
    assert!(machine.arm7tdmi_halted);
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
    assert!(machine.arm7tdmi_halted);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    let resumed_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert!(!machine.arm7tdmi_halted);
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
    initialize_arm7tdmi_instruction_execution(&mut machine, GBA_BIOS_HALT_REQUEST_INSTRUCTION_ADDRESS);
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
    assert!(machine.arm7tdmi_halted);

    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.request_interrupts(GbaInterruptKind::Timer0.bit_mask());
            Ok(())
        })
        .unwrap();

    let resumed_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert!(!machine.arm7tdmi_halted);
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
fn bios_execution_can_clear_the_post_boot_flag() {
    let mut bios_bytes = [0u8; GBA_BIOS_BYTE_COUNT];
    bios_bytes[0x0000..0x0004].copy_from_slice(&ARM_OPCODE_STRB_R0_TO_R1.to_le_bytes());
    bios_bytes[0x0004..0x0008].copy_from_slice(&ARM_OPCODE_MOV_R2_IMMEDIATE_0X11.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_bios_bytes(&bios_bytes).unwrap();
    initialize_arm7tdmi_instruction_execution(&mut machine, GBA_BIOS_HALT_REQUEST_INSTRUCTION_ADDRESS);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.post_boot_flag(), 0);
            Ok(())
        })
        .unwrap();

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x11);
}

#[test]
fn non_bios_execution_cannot_write_system_control_registers_or_enter_halt() {
    let program_instruction_address = 0x0200_0300;
    let mut machine = GbaMachine::new().unwrap();
    write_word(&mut machine, program_instruction_address, ARM_OPCODE_STRB_R0_TO_R1);
    write_word(&mut machine, program_instruction_address + 4, ARM_OPCODE_STRB_R0_TO_R2);
    write_word(&mut machine, program_instruction_address + 8, ARM_OPCODE_MOV_R3_IMMEDIATE_0X11);
    initialize_arm7tdmi_instruction_execution(&mut machine, program_instruction_address);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(1, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?;
            register_file.write_register(2, GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_HALTCNT_OFFSET))
        })
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 1))
        .unwrap();

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.post_boot_flag(), 1);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?, 0x0001);
            Ok(())
        })
        .unwrap();

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert!(!machine.arm7tdmi_halted);
    machine
        .memory_map
        .with_io_register_bank(|register_bank| {
            assert_eq!(register_bank.post_boot_flag(), 1);
            assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?, 0x0001);
            Ok(())
        })
        .unwrap();

    let (executed_instruction_count, _serviced_dma_transfer_count) = step_machine_until_executed_arm7tdmi_instruction_count(&mut machine, 1);

    assert_eq!(executed_instruction_count, 1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x11);
}
