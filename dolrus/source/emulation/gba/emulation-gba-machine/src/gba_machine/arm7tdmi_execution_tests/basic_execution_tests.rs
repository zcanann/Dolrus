use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

use super::super::GbaMachine;
use super::execution_test_support::{write_halfword, write_word};
use crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionExecutionOutcome;

#[test]
fn executes_next_arm_instruction_and_advances_the_biased_program_counter() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0000;
    write_word(&mut machine, instruction_address, 0xE3A0_0001);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0xE3A0_0001);
    assert_eq!(instruction_step.cycle_count(), 6);
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(_)
    ));
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 1);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 12
    );
}

#[test]
fn executes_next_thumb_instruction_and_advances_the_biased_program_counter() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0100;
    write_halfword(&mut machine, instruction_address, 0x21AB);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0x0000_21AB);
    assert_eq!(instruction_step.cycle_count(), 3);
    assert!(matches!(
        instruction_step.execution_outcome(),
        GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(_)
    ));
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xAB);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
}

#[test]
fn executes_arm_loads_through_the_machine_memory_map() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0200;
    let data_address = 0x0200_0300;
    write_word(&mut machine, instruction_address, 0xE590_1000);
    write_word(&mut machine, data_address, 0x1357_9BDF);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.cycle_count(), 13);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1357_9BDF);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 12
    );
}

#[test]
fn ignores_arm_bios_halfword_stores_instead_of_failing_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0400;
    write_word(&mut machine, instruction_address, 0xE0C1_60B2);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x0000_0001)?;
            register_file.write_register(6, 0x0000_A5A5)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0xE0C1_60B2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0003);
    assert_eq!(machine.memory_map.read_u8(0x0000_0000).unwrap(), 0x00);
    assert_eq!(machine.memory_map.read_u8(0x0000_0001).unwrap(), 0x00);
}

#[test]
fn executes_arm_halfword_stores_through_mirrored_iwram_window() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0410;
    let mirrored_iwram_destination_address = 0x0300_883C;
    let canonical_iwram_destination_address = 0x0300_083C;
    write_word(&mut machine, instruction_address, 0xE0C1_60B2);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, mirrored_iwram_destination_address)?;
            register_file.write_register(6, 0x0000_29FC)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0xE0C1_60B2);
    assert_eq!(
        machine
            .memory_map
            .load(canonical_iwram_destination_address, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x29FC
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        mirrored_iwram_destination_address + 2
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 12
    );
}

#[test]
fn reports_unmapped_rotated_store_after_loading_a_word_from_a_misaligned_iwram_slot_without_corrupting_irq_sp() {
    let mut machine = GbaMachine::new().unwrap();
    let load_instruction_address = 0x0200_0420;
    let store_instruction_address = load_instruction_address + 4;
    let misaligned_local_slot_address = 0x0300_7DE6;
    let aligned_local_slot_address = misaligned_local_slot_address - 2;
    let banked_irq_stack_pointer = 0x0300_7F74;
    let system_stack_pointer = 0x0300_7E1E;

    write_word(&mut machine, load_instruction_address, 0xE51B_2034);
    write_word(&mut machine, store_instruction_address, 0xE582_0000);
    write_word(&mut machine, aligned_local_slot_address, 0x0300_7DEE);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0010)?;
            register_file.write_register(11, 0x0300_7E1A)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, banked_irq_stack_pointer)?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, system_stack_pointer)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, load_instruction_address + 8)
        })
        .unwrap();

    let load_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(load_instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(load_instruction_step.instruction_address(), load_instruction_address);
    assert_eq!(load_instruction_step.opcode_bits(), 0xE51B_2034);
    assert_eq!(
        machine
            .memory_map
            .load(aligned_local_slot_address, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x0300_7DEE
    );
    assert_eq!(
        machine
            .memory_map
            .load(misaligned_local_slot_address, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x7DEE_0300
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x7DEE_0300);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        store_instruction_address + 8
    );

    let store_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();
    assert!(
        store_error
            .message()
            .contains("address 0x7DEE0300 is not mapped to a bus device")
    );

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, banked_irq_stack_pointer);
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            assert_eq!(register_file.read_register(ARM_STACK_POINTER_REGISTER_INDEX)?, system_stack_pointer);
            Ok(())
        })
        .unwrap();
}

#[test]
fn unsupported_arm_opcode_errors_include_register_fetch_and_recent_control_transfer_context() {
    let mut machine = GbaMachine::new().unwrap();
    let first_instruction_address = 0x0200_0000;
    let branch_target_address = 0x0200_0100;
    write_word(&mut machine, first_instruction_address, 0xEA00_003E);
    write_word(&mut machine, branch_target_address, 0x9796_9594);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, first_instruction_address + 8))
        .unwrap();

    let first_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(first_instruction_step.instruction_address(), first_instruction_address);
    assert!(
        execution_error
            .message()
            .contains("gba machine ARM7TDMI does not yet support Arm opcode 0x97969594 at instruction address 0x02000100")
    );
    assert!(execution_error.message().contains("registers:"));
    assert!(
        execution_error
            .message()
            .contains("current fetch window (Arm, current=0x02000100):")
    );
    assert!(execution_error.message().contains("=> 0x02000100: 0x97969594"));
    assert!(execution_error.message().contains("link-register word window"));
    assert!(execution_error.message().contains("stack word window"));
    assert!(
        execution_error
            .message()
            .contains("recent program status register changes:")
    );
    assert!(execution_error.message().contains("recent data loads:"));
    assert!(
        execution_error
            .message()
            .contains("recent general register writes:")
    );
    assert!(execution_error.message().contains("recent work RAM writes:"));
    assert!(
        execution_error
            .message()
            .contains("tracked work RAM writes for recent control transfer addresses:")
    );
    assert!(
        execution_error
            .message()
            .contains("recent HLE software interrupts:")
    );
    assert!(execution_error.message().contains("recent control transfers:"));
    assert!(
        execution_error
            .message()
            .contains("recent control transfer target windows:")
    );
    assert!(
        execution_error
            .message()
            .contains("Arm 0x02000000: 0xEA00003E -> Arm 0x02000100")
    );
    assert!(
        execution_error
            .message()
            .contains("Arm target from Arm 0x02000000 (current=0x02000100):")
    );
}

#[test]
fn unsupported_arm_opcode_errors_track_the_last_work_ram_write_for_a_recent_branch_target() {
    let mut machine = GbaMachine::new().unwrap();
    let store_instruction_address = 0x0200_0080;
    let branch_instruction_address = store_instruction_address + 4;
    let unsupported_instruction_address = 0x0200_0100;
    write_word(&mut machine, store_instruction_address, 0xE581_0000);
    write_word(&mut machine, branch_instruction_address, 0xEA00_001D);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x9796_9594)?;
            register_file.write_register(1, unsupported_instruction_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, store_instruction_address + 8)
        })
        .unwrap();

    let store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let branch_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(store_instruction_step.instruction_address(), store_instruction_address);
    assert_eq!(branch_instruction_step.instruction_address(), branch_instruction_address);
    assert!(
        execution_error
            .message()
            .contains("tracked work RAM writes for recent control transfer addresses:")
    );
    assert!(
        execution_error
            .message()
            .contains("target Arm 0x02000100: Arm 0x02000080: store16 0x02000100 <- 0x00009594")
    );
}

#[test]
fn unsupported_arm_opcode_errors_track_hle_work_ram_writes_for_a_recent_branch_target() {
    let mut rom_bytes = vec![0xFF; 0x200];
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEF00_000Bu32.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x9796_9594u32.to_le_bytes());

    let mut machine = GbaMachine::new().unwrap();
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x0800_0100)?;
            register_file.write_register(1, 0x0200_0200)?;
            register_file.write_register(2, 0x0400_0001)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
        })
        .unwrap();

    let software_interrupt_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let branch_instruction_address = 0x0200_0000;
    write_word(&mut machine, branch_instruction_address, 0xEA00_007E);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, branch_instruction_address + 8))
        .unwrap();
    let branch_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(software_interrupt_step.instruction_address(), 0x0800_0000);
    assert_eq!(branch_instruction_step.instruction_address(), branch_instruction_address);
    assert!(
        execution_error
            .message()
            .contains("tracked work RAM writes for recent control transfer addresses:")
    );
    assert!(
        execution_error
            .message()
            .contains("target Arm 0x02000200: Arm 0x08000000 HLE CpuSet: store32 0x02000200 <- 0x97969594")
    );
}

#[test]
fn unsupported_arm_opcode_errors_include_current_stack_window_producer_sections() {
    let mut machine = GbaMachine::new().unwrap();
    let source_store_instruction_address = 0x0200_0114;
    let source_load_instruction_address = 0x0200_0118;
    let store_instruction_address = 0x0200_0120;
    let unsupported_instruction_address = store_instruction_address + 4;
    let source_address = 0x0200_0300;
    write_word(&mut machine, source_store_instruction_address, 0xE580_2000);
    write_word(&mut machine, source_load_instruction_address, 0xE590_3000);
    write_word(&mut machine, source_load_instruction_address + 4, 0xE1A0_0000);
    write_word(&mut machine, store_instruction_address, 0xE1C1_30B0);
    write_word(&mut machine, unsupported_instruction_address, 0x9796_9594);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, 0x0300_7E72)?;
            register_file.write_register(2, 0x0000_002E)?;
            register_file.write_register(13, 0x0300_7E72)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_store_instruction_address + 8)
        })
        .unwrap();

    let source_store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let source_load_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let noop_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(source_store_instruction_step.instruction_address(), source_store_instruction_address);
    assert_eq!(source_load_instruction_step.instruction_address(), source_load_instruction_address);
    assert_eq!(noop_instruction_step.instruction_address(), source_load_instruction_address + 4);
    assert_eq!(store_instruction_step.instruction_address(), store_instruction_address);
    assert!(
        execution_error
            .message()
            .contains("tracked work RAM writes for current stack window addresses:")
    );
    assert!(
        execution_error
            .message()
            .contains("0x03007E72: Arm 0x02000120: store16 0x03007E72 <- 0x0000002E")
    );
    assert!(
        execution_error
            .message()
            .contains("current stack window producer instruction windows:")
    );
    assert!(
        execution_error
            .message()
            .contains("current stack window producer source loads:")
    );
    assert!(
        execution_error
            .message()
            .contains("Arm 0x02000118: load32 0x02000300 -> 0x0000002E")
    );
    assert!(
        execution_error
            .message()
            .contains("Arm 0x02000120 producer for 0x03007E72 (current=0x02000120):")
    );
    assert!(execution_error.message().contains("=> 0x02000120: 0xE1C130B0"));
}
