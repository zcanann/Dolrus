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
fn unsupported_arm_opcode_errors_include_recent_hle_software_interrupt_history() {
    const ARM_DIV_SWI_OPCODE: u32 = 0xEF00_0006;

    let mut machine = GbaMachine::new().unwrap();
    let software_interrupt_instruction_address = 0x0200_0020;
    let unsupported_instruction_address = software_interrupt_instruction_address + 4;
    write_word(&mut machine, software_interrupt_instruction_address, ARM_DIV_SWI_OPCODE);
    write_word(&mut machine, unsupported_instruction_address, 0x9796_9594);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 9)?;
            register_file.write_register(1, 3)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, software_interrupt_instruction_address + 8)
        })
        .unwrap();

    let software_interrupt_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(software_interrupt_step.instruction_address(), software_interrupt_instruction_address);
    assert!(
        execution_error
            .message()
            .contains("recent HLE software interrupts:")
    );
    assert!(
        execution_error
            .message()
            .contains("Arm 0x02000020: Div { denominator: 3, numerator: 9 }")
    );
}

#[test]
fn unsupported_arm_opcode_errors_include_recent_program_status_register_history() {
    let mut machine = GbaMachine::new().unwrap();
    let compare_instruction_address = 0x0200_0040;
    let unsupported_instruction_address = compare_instruction_address + 4;
    write_word(&mut machine, compare_instruction_address, 0xE350_0000);
    write_word(&mut machine, unsupported_instruction_address, 0x9796_9594);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, compare_instruction_address + 8)
        })
        .unwrap();

    let compare_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(compare_instruction_step.instruction_address(), compare_instruction_address);
    assert!(
        execution_error
            .message()
            .contains("recent program status register changes:")
    );
    assert!(execution_error.message().contains("Arm 0x02000040: 0xE3500000"));
    assert!(
        execution_error
            .message()
            .contains("cpsr 0x0000001F -> 0x6000001F")
    );
}

#[test]
fn unsupported_arm_opcode_errors_include_recent_data_load_history() {
    let mut machine = GbaMachine::new().unwrap();
    let load_instruction_address = 0x0200_0050;
    let loaded_value_address = 0x0200_0300;
    let unsupported_instruction_address = load_instruction_address + 4;
    write_word(&mut machine, load_instruction_address, 0xE590_1000);
    write_word(&mut machine, loaded_value_address, 0x1357_9BDF);
    write_word(&mut machine, unsupported_instruction_address, 0x9796_9594);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, loaded_value_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, load_instruction_address + 8)
        })
        .unwrap();

    let load_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(load_instruction_step.instruction_address(), load_instruction_address);
    assert!(execution_error.message().contains("recent data loads:"));
    assert!(
        execution_error
            .message()
            .contains("Arm 0x02000050: load32 0x02000300 -> 0x13579BDF")
    );
}

#[test]
fn unsupported_arm_opcode_errors_include_recent_general_register_write_history() {
    let mut machine = GbaMachine::new().unwrap();
    let move_instruction_address = 0x0200_0054;
    let unsupported_instruction_address = move_instruction_address + 4;
    write_word(&mut machine, move_instruction_address, 0xE3A0_1000);
    write_word(&mut machine, unsupported_instruction_address, 0x9796_9594);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x0300_7E60)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, move_instruction_address + 8)
        })
        .unwrap();

    let move_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(move_instruction_step.instruction_address(), move_instruction_address);
    assert!(
        execution_error
            .message()
            .contains("recent general register writes:")
    );
    assert!(
        execution_error
            .message()
            .contains("Arm 0x02000054: 0xE3A01000 r1 0x03007E60 -> 0x00000000")
    );
}

#[test]
fn unsupported_arm_opcode_errors_include_recent_work_ram_write_history() {
    let mut machine = GbaMachine::new().unwrap();
    let store_instruction_address = 0x0200_0060;
    let unsupported_instruction_address = store_instruction_address + 4;
    write_word(&mut machine, store_instruction_address, 0xE581_0000);
    write_word(&mut machine, unsupported_instruction_address, 0x9796_9594);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 0x1234_5678)?;
            register_file.write_register(1, 0x02FC_0C64)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, store_instruction_address + 8)
        })
        .unwrap();

    let store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(store_instruction_step.instruction_address(), store_instruction_address);
    assert_eq!(
        machine
            .memory_map
            .load(0x0200_0C64, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x1234_5678
    );
    assert!(execution_error.message().contains("recent work RAM writes:"));
    assert!(execution_error.message().contains("Arm 0x02000060:"));
    assert!(execution_error.message().contains("store16 0x02FC0C64"));
    assert!(execution_error.message().contains("store16 0x02FC0C66"));
    assert!(execution_error.message().contains("ewram=0x02000C64"));
    assert!(execution_error.message().contains("0x00005678"));
    assert!(execution_error.message().contains("0x00001234"));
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
fn unsupported_arm_opcode_errors_include_current_stack_window_producer_instruction_windows() {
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
            .contains("source word window (current=0x02000300):")
    );
    assert!(execution_error.message().contains("=> 0x02000300: 0x0000002E"));
    assert!(
        execution_error
            .message()
            .contains("provenance: ldr r3, [r0, +#0x0]; pre r0=0x02000300, effective 0x02000300, loaded r3=0x0000002E")
    );
    assert!(execution_error.message().contains("base register source: none"));
    assert!(
        execution_error
            .message()
            .contains("source write: Arm 0x02000114: store16 0x02000300 <- 0x0000002E")
    );
    assert!(
        execution_error
            .message()
            .contains("provenance: str r2, [r0, +#0x0]; pre r0=0x02000300, effective 0x02000300, stored r2=0x0000002E")
    );
    assert!(
        execution_error
            .message()
            .contains("source register source: none")
    );
    assert!(
        execution_error
            .message()
            .contains("Arm 0x02000120 producer for 0x03007E72 (current=0x02000120):")
    );
    assert!(execution_error.message().contains("=> 0x02000120: 0xE1C130B0"));
}

#[test]
fn unsupported_arm_opcode_errors_chain_nested_load_sources_for_current_stack_window_producers() {
    let mut machine = GbaMachine::new().unwrap();
    let pointer_load_instruction_address = 0x0200_0110;
    let value_load_instruction_address = 0x0200_0114;
    let noop_instruction_address = 0x0200_0118;
    let store_instruction_address = 0x0200_011C;
    let unsupported_instruction_address = 0x0200_0120;
    let pointer_source_address = 0x0200_0400;
    let value_source_address = 0x0200_0300;
    write_word(&mut machine, pointer_load_instruction_address, 0xE596_0000);
    write_word(&mut machine, value_load_instruction_address, 0xE590_3000);
    write_word(&mut machine, noop_instruction_address, 0xE1A0_0000);
    write_word(&mut machine, store_instruction_address, 0xE1C1_30B0);
    write_word(&mut machine, unsupported_instruction_address, 0x9796_9594);
    write_word(&mut machine, pointer_source_address, value_source_address);
    write_word(&mut machine, value_source_address, 0x0000_002E);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(1, 0x0300_7E72)?;
            register_file.write_register(6, pointer_source_address)?;
            register_file.write_register(13, 0x0300_7E72)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, pointer_load_instruction_address + 8)
        })
        .unwrap();

    let pointer_load_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let value_load_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let noop_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(pointer_load_instruction_step.instruction_address(), pointer_load_instruction_address);
    assert_eq!(value_load_instruction_step.instruction_address(), value_load_instruction_address);
    assert_eq!(noop_instruction_step.instruction_address(), noop_instruction_address);
    assert_eq!(store_instruction_step.instruction_address(), store_instruction_address);
    assert!(
        execution_error
            .message()
            .contains("base register source: Arm 0x02000110: 0xE5960000 r0 0x00000000 -> 0x02000300")
    );
    assert!(
        execution_error
            .message()
            .contains("source load: Arm 0x02000110: load32 0x02000400 -> 0x02000300")
    );
    assert!(
        execution_error
            .message()
            .contains("provenance: ldr r0, [r6, +#0x0]; pre r6=0x02000400, effective 0x02000400, loaded r0=0x02000300")
    );
    assert!(execution_error.message().contains("base register source: none"));
    assert!(execution_error.message().contains("source write: none"));
}

#[test]
fn unsupported_arm_opcode_errors_chain_multi_load_register_sources_for_current_stack_window_producers() {
    let mut machine = GbaMachine::new().unwrap();
    let block_load_instruction_address = 0x0200_0110;
    let source_store_instruction_address = 0x0200_0114;
    let source_load_instruction_address = 0x0200_0118;
    let store_instruction_address = 0x0200_011C;
    let unsupported_instruction_address = 0x0200_0120;
    let source_address = 0x0200_0300;
    let intermediate_source_address = 0x0200_0400;
    write_word(&mut machine, block_load_instruction_address, 0xE8B0_00F0);
    write_word(&mut machine, source_store_instruction_address, 0xE1C1_60B0);
    write_word(&mut machine, source_load_instruction_address, 0xE592_3000);
    write_word(&mut machine, store_instruction_address, 0xE1C8_30B0);
    write_word(&mut machine, unsupported_instruction_address, 0x9796_9594);
    write_word(&mut machine, source_address, 0x1111_1111);
    write_word(&mut machine, source_address + 4, 0x2222_2222);
    write_word(&mut machine, source_address + 8, 0x0000_002E);
    write_word(&mut machine, source_address + 12, 0x3333_3333);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, intermediate_source_address)?;
            register_file.write_register(2, intermediate_source_address)?;
            register_file.write_register(8, 0x0300_7E72)?;
            register_file.write_register(13, 0x0300_7E72)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, block_load_instruction_address + 8)
        })
        .unwrap();

    let block_load_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let source_store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let source_load_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(block_load_instruction_step.instruction_address(), block_load_instruction_address);
    assert_eq!(source_store_instruction_step.instruction_address(), source_store_instruction_address);
    assert_eq!(source_load_instruction_step.instruction_address(), source_load_instruction_address);
    assert_eq!(store_instruction_step.instruction_address(), store_instruction_address);
    assert!(
        execution_error
            .message()
            .contains("source register source: Arm 0x02000110: 0xE8B000F0 r6 0x00000000 -> 0x0000002E")
    );
    assert!(
        execution_error
            .message()
            .contains("source load: Arm 0x02000110: load32 0x02000308 -> 0x0000002E")
    );
    assert!(
        execution_error
            .message()
            .contains("provenance: ldmia r0!, {r4-r7}; pre r0=0x02000300, effective 0x02000308, loaded r6=0x0000002E, writeback r0=0x02000310")
    );
    assert!(
        execution_error
            .message()
            .contains("source write: Arm 0x02000114: store16 0x02000400 <- 0x0000002E")
    );
    assert!(execution_error.message().contains("base register source: none"));
}

#[test]
fn unsupported_arm_opcode_errors_chain_block_store_register_sources_for_watched_stack_producers() {
    let mut machine = GbaMachine::new().unwrap();
    let source_load_instruction_address = 0x0200_0110;
    let block_store_instruction_address = 0x0200_0114;
    let watched_stack_load_instruction_address = 0x0200_0118;
    let watched_stack_store_instruction_address = 0x0200_011C;
    let unsupported_instruction_address = 0x0200_0120;
    let source_address = 0x0200_0300;
    write_word(&mut machine, source_load_instruction_address, 0xE590_6000);
    write_word(&mut machine, block_store_instruction_address, 0xE92D_0070);
    write_word(&mut machine, watched_stack_load_instruction_address, 0xE59D_3008);
    write_word(&mut machine, watched_stack_store_instruction_address, 0xE1C1_30B0);
    write_word(&mut machine, unsupported_instruction_address, 0x9796_9594);
    write_word(&mut machine, source_address, 0x0000_002E);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, 0x0300_7E72)?;
            register_file.write_register(4, 0x1111_1111)?;
            register_file.write_register(5, 0x2222_2222)?;
            register_file.write_register(13, 0x0300_7E74)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_load_instruction_address + 8)
        })
        .unwrap();

    let source_load_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let block_store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let watched_stack_load_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let watched_stack_store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(source_load_instruction_step.instruction_address(), source_load_instruction_address);
    assert_eq!(block_store_instruction_step.instruction_address(), block_store_instruction_address);
    assert_eq!(
        watched_stack_load_instruction_step.instruction_address(),
        watched_stack_load_instruction_address
    );
    assert_eq!(
        watched_stack_store_instruction_step.instruction_address(),
        watched_stack_store_instruction_address
    );
    assert!(
        execution_error
            .message()
            .contains("source write: Arm 0x02000114: store16 0x03007E70 <- 0x0000002E")
    );
    assert!(
        execution_error
            .message()
            .contains("provenance: stmdb r13!, {r4-r6}; pre r13=0x03007E74, effective 0x03007E70, stored r6=0x0000002E, writeback r13=0x03007E68")
    );
    assert!(
        execution_error
            .message()
            .contains("source register source: Arm 0x02000110: 0xE5906000 r6 0x00000000 -> 0x0000002E")
    );
    assert!(execution_error.message().contains("base register source: none"));
}

#[test]
fn unsupported_arm_opcode_errors_do_not_mislabel_later_work_ram_writes_as_load_sources() {
    let mut machine = GbaMachine::new().unwrap();
    let source_load_instruction_address = 0x0200_0110;
    let watched_stack_store_instruction_address = 0x0200_0114;
    let later_source_store_instruction_address = 0x0200_0118;
    let unsupported_instruction_address = 0x0200_011C;
    let source_address = 0x0300_7E30;
    write_word(&mut machine, source_load_instruction_address, 0xE590_6000);
    write_word(&mut machine, watched_stack_store_instruction_address, 0xE1C1_60B0);
    write_word(&mut machine, later_source_store_instruction_address, 0xE580_2000);
    write_word(&mut machine, unsupported_instruction_address, 0x9796_9594);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, 0x0300_7E72)?;
            register_file.write_register(2, 0x0000_5656)?;
            register_file.write_register(6, 0xDEAD_BEEF)?;
            register_file.write_register(13, 0x0300_7E72)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_load_instruction_address + 8)
        })
        .unwrap();

    let source_load_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let watched_stack_store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let later_source_store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(source_load_instruction_step.instruction_address(), source_load_instruction_address);
    assert_eq!(
        watched_stack_store_instruction_step.instruction_address(),
        watched_stack_store_instruction_address
    );
    assert_eq!(
        later_source_store_instruction_step.instruction_address(),
        later_source_store_instruction_address
    );
    assert!(
        execution_error
            .message()
            .contains("source write: none before load; latest retained write is later: Arm 0x02000118: store16 0x03007E30 <- 0x00005656")
    );
    assert!(
        !execution_error
            .message()
            .contains("source write: Arm 0x02000118: store16 0x03007E30 <- 0x00005656")
    );
}

#[test]
fn unsupported_thumb_opcode_errors_chain_thumb_pop_sources_for_watched_stack_producers() {
    let mut machine = GbaMachine::new().unwrap();
    let source_load_instruction_address = 0x0200_0110;
    let push_instruction_address = source_load_instruction_address + 2;
    let pop_instruction_address = push_instruction_address + 2;
    let watched_stack_store_instruction_address = pop_instruction_address + 2;
    let unsupported_instruction_address = watched_stack_store_instruction_address + 2;
    let source_address = 0x0200_0300;
    write_halfword(&mut machine, source_load_instruction_address, 0x6806);
    write_halfword(&mut machine, push_instruction_address, 0xB440);
    write_halfword(&mut machine, pop_instruction_address, 0xBC08);
    write_halfword(&mut machine, watched_stack_store_instruction_address, 0x800B);
    write_halfword(&mut machine, unsupported_instruction_address, 0xBE00);
    write_word(&mut machine, source_address, 0x0000_002E);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, source_address)?;
            register_file.write_register(1, 0x0300_7E72)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, 0x0300_7E74)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_load_instruction_address + 4)
        })
        .unwrap();

    let source_load_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let push_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let pop_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let watched_stack_store_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let execution_error = machine.execute_next_arm7tdmi_instruction().unwrap_err();

    assert_eq!(source_load_instruction_step.instruction_address(), source_load_instruction_address);
    assert_eq!(push_instruction_step.instruction_address(), push_instruction_address);
    assert_eq!(pop_instruction_step.instruction_address(), pop_instruction_address);
    assert_eq!(
        watched_stack_store_instruction_step.instruction_address(),
        watched_stack_store_instruction_address
    );
    assert!(
        execution_error
            .message()
            .contains("Thumb 0x02000114: load32 0x03007E70 -> 0x0000002E")
    );
    assert!(
        execution_error
            .message()
            .contains("provenance: ldmia r13!, {r3}; pre r13=0x03007E70, effective 0x03007E70, loaded r3=0x0000002E, writeback r13=0x03007E74")
    );
    assert!(
        execution_error
            .message()
            .contains("base register source: Thumb 0x02000112: 0xB440 r13 0x03007E74 -> 0x03007E70")
    );
    assert!(
        execution_error
            .message()
            .contains("source write: Thumb 0x02000112: store16 0x03007E70 <- 0x0000002E")
    );
    assert!(
        execution_error
            .message()
            .contains("provenance: stmdb r13!, {r6}; pre r13=0x03007E74, effective 0x03007E70, stored r6=0x0000002E, writeback r13=0x03007E70")
    );
    assert!(
        execution_error
            .message()
            .contains("source register source: Thumb 0x02000110: 0x6806 r6 0x00000000 -> 0x0000002E")
    );
    assert!(execution_error.message().contains("base register source: none"));
}
