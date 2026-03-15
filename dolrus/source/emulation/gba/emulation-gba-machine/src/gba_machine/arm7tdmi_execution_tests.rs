use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};
use emulation_gba_io::GBA_IO_REGISTER_WAITCNT_OFFSET;

use super::GbaMachine;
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
fn skips_the_sequential_program_counter_advance_after_control_transfer_execution() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0400;
    write_word(&mut machine, instruction_address, 0xEA00_0001);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 0x14
    );
}

#[test]
fn arm_control_transfer_refills_game_pak_pipeline_using_waitcnt_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let target_instruction_address = 0x0800_0010;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0002u32.to_le_bytes());
    rom_bytes[0x0010..0x0014].copy_from_slice(&0xE3A0_0007u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();

    let branch_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(branch_step.instruction_address(), instruction_address);
    assert_eq!(branch_step.opcode_bits(), 0xEA00_0002);
    assert_eq!(branch_step.cycle_count(), 16);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        target_instruction_address + 8
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), target_instruction_address);
    assert_eq!(target_step.opcode_bits(), 0xE3A0_0007);
    assert_eq!(target_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 7);
}

#[test]
fn thumb_control_transfer_refills_pipeline_with_the_target_execution_width() {
    let mut machine = GbaMachine::new().unwrap();
    let thumb_instruction_address = 0x0200_0100;
    let arm_instruction_address = 0x0200_0200;
    write_halfword(&mut machine, thumb_instruction_address, 0x4700);
    write_word(&mut machine, arm_instruction_address, 0xE3A0_1001);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, arm_instruction_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, thumb_instruction_address + 4)
        })
        .unwrap();

    let branch_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(branch_step.instruction_address(), thumb_instruction_address);
    assert_eq!(branch_step.opcode_bits(), 0x0000_4700);
    assert_eq!(branch_step.cycle_count(), 15);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        arm_instruction_address + 8
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), arm_instruction_address);
    assert_eq!(target_step.opcode_bits(), 0xE3A0_1001);
    assert_eq!(target_step.cycle_count(), 6);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 1);
}

#[test]
fn game_pak_prefetch_can_cover_multiple_future_arm_fetches_after_a_non_rom_load() {
    let baseline_cycle_counts = execute_three_arm_prefetch_test_steps(build_arm_game_pak_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_three_arm_prefetch_test_steps(build_arm_game_pak_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [13, 4, 4]);
    assert_eq!(prefetched_cycle_counts, [11, 1, 1]);
}

#[test]
fn game_pak_prefetch_can_cover_multiple_future_thumb_fetches_after_a_non_rom_load() {
    let baseline_cycle_counts = execute_four_thumb_prefetch_test_steps(build_thumb_game_pak_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_four_thumb_prefetch_test_steps(build_thumb_game_pak_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [11, 2, 2, 2]);
    assert_eq!(prefetched_cycle_counts, [9, 1, 1, 1]);
}

#[test]
fn arm_game_pak_literal_loads_pay_the_rom_fetch_penalty_after_the_data_access() {
    let non_rom_cycle_counts = execute_two_arm_prefetch_test_steps(build_arm_game_pak_prefetch_test_machine(0x0414));
    let rom_literal_cycle_counts = execute_two_arm_prefetch_test_steps(build_arm_game_pak_literal_load_test_machine(0x0414));

    assert_eq!(non_rom_cycle_counts, [13, 4]);
    assert_eq!(rom_literal_cycle_counts, [15, 4]);
}

#[test]
fn thumb_game_pak_literal_loads_pay_the_rom_fetch_penalty_after_the_data_access() {
    let non_rom_cycle_counts = execute_two_thumb_prefetch_test_steps(build_thumb_game_pak_prefetch_test_machine(0x0414));
    let rom_literal_cycle_counts = execute_two_thumb_prefetch_test_steps(build_thumb_game_pak_literal_load_test_machine(0x0414));

    assert_eq!(non_rom_cycle_counts, [11, 2]);
    assert_eq!(rom_literal_cycle_counts, [13, 2]);
}

#[test]
fn arm_game_pak_load_multiple_uses_mgba_block_transfer_timing() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0800;
    let data_address = 0x0800_0100;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0100..0x0104].copy_from_slice(&0x1111_2222u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x3333_4444u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, instruction_address, 0xE8B0_0006);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0xE8B0_0006);
    assert_eq!(instruction_step.cycle_count(), 15);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), data_address + 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x1111_2222);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x3333_4444);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 12
    );
}

#[test]
fn thumb_game_pak_load_multiple_uses_mgba_block_transfer_timing() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0820;
    let data_address = 0x0800_0100;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0100..0x0104].copy_from_slice(&0xAAAA_0001u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0xBBBB_0002u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_halfword(&mut machine, instruction_address, 0xC806);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0x0000_C806);
    assert_eq!(instruction_step.cycle_count(), 12);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), data_address + 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xAAAA_0001);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0xBBBB_0002);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        instruction_address + 6
    );
}

#[test]
fn arm_game_pak_load_multiple_program_counter_load_refills_the_arm_pipeline_using_waitcnt_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0840;
    let data_address = 0x0800_0100;
    let target_instruction_address: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0020..0x0024].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0xAAAA_0001u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&target_instruction_address.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, instruction_address, 0xE8B0_8002);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let block_transfer_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(block_transfer_step.instruction_address(), instruction_address);
    assert_eq!(block_transfer_step.opcode_bits(), 0xE8B0_8002);
    assert_eq!(block_transfer_step.cycle_count(), 25);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), data_address + 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xAAAA_0001);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        target_instruction_address + 8
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), target_instruction_address);
    assert_eq!(target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(target_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
}

#[test]
fn arm_special_game_pak_load_multiple_program_counter_load_refills_the_thumb_pipeline_using_the_restored_execution_mode() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0860;
    let data_address = 0x0800_0100;
    let target_instruction_address: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0020..0x0022].copy_from_slice(&0x2207u16.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0xBBBB_0002u32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x0800_0021u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, instruction_address, 0xE8D0_8002);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
            let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
            saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
            register_file.set_saved_program_status_register(saved_program_status_register)?;
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let block_transfer_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(block_transfer_step.instruction_address(), instruction_address);
    assert_eq!(block_transfer_step.opcode_bits(), 0xE8D0_8002);
    assert_eq!(block_transfer_step.cycle_count(), 21);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0xBBBB_0002);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        target_instruction_address + 4
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(target_step.instruction_address(), target_instruction_address);
    assert_eq!(target_step.opcode_bits(), 0x0000_2207);
    assert_eq!(target_step.cycle_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 7);
}

#[test]
fn thumb_game_pak_pop_program_counter_load_refills_the_thumb_pipeline_using_waitcnt_cycles() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0880;
    let data_address = 0x0800_0100;
    let target_instruction_address: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0020..0x0022].copy_from_slice(&0x2105u16.to_le_bytes());
    rom_bytes[0x0100..0x0104].copy_from_slice(&0xCAFE_BABEu32.to_le_bytes());
    rom_bytes[0x0104..0x0108].copy_from_slice(&0x0800_0021u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_halfword(&mut machine, instruction_address, 0xBD01);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let block_transfer_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(block_transfer_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(block_transfer_step.instruction_address(), instruction_address);
    assert_eq!(block_transfer_step.opcode_bits(), 0x0000_BD01);
    assert_eq!(block_transfer_step.cycle_count(), 18);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0xCAFE_BABE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), data_address + 8);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        target_instruction_address + 4
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(target_step.instruction_address(), target_instruction_address);
    assert_eq!(target_step.opcode_bits(), 0x0000_2105);
    assert_eq!(target_step.cycle_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_single_data_transfer_program_counter_control_transfer() {
    let mut baseline_machine = build_arm_game_pak_load_program_counter_prefetch_test_machine(0x0404);
    let baseline_load_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_load_step.opcode_bits(), 0xE590_F000);
    assert_eq!(baseline_load_step.cycle_count(), 22);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0028
    );
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(baseline_target_step.cycle_count(), 6);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );

    let mut prefetched_machine = build_arm_game_pak_load_program_counter_prefetch_test_machine(0x4404);
    let prefetched_load_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_load_step.opcode_bits(), 0xE590_F000);
    assert_eq!(prefetched_load_step.cycle_count(), 21);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0028
    );
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(prefetched_target_step.cycle_count(), 6);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_load_multiple_program_counter_control_transfer() {
    let mut baseline_machine = build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(0x0404);
    let baseline_block_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_block_transfer_step.opcode_bits(), 0xE8B0_8002);
    assert_eq!(baseline_block_transfer_step.cycle_count(), 23);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xAAAA_0001
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(baseline_target_step.cycle_count(), 6);

    let mut prefetched_machine = build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(0x4404);
    let prefetched_block_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_block_transfer_step.opcode_bits(), 0xE8B0_8002);
    assert_eq!(prefetched_block_transfer_step.cycle_count(), 22);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xAAAA_0001
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(prefetched_target_step.cycle_count(), 6);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_pop_program_counter_control_transfer() {
    let mut baseline_machine = build_thumb_game_pak_pop_program_counter_prefetch_test_machine(0x0404);
    let baseline_block_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_block_transfer_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_block_transfer_step.opcode_bits(), 0x0000_BD01);
    assert_eq!(baseline_block_transfer_step.cycle_count(), 14);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2105);
    assert_eq!(baseline_target_step.cycle_count(), 3);

    let mut prefetched_machine = build_thumb_game_pak_pop_program_counter_prefetch_test_machine(0x4404);
    let prefetched_block_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_block_transfer_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_block_transfer_step.opcode_bits(), 0x0000_BD01);
    assert_eq!(prefetched_block_transfer_step.cycle_count(), 13);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2105);
    assert_eq!(prefetched_target_step.cycle_count(), 3);
}

#[test]
fn arm_game_pak_prefetch_banks_future_fetches_from_the_corrected_iwram_load_multiple_body() {
    let baseline_cycle_counts = execute_three_arm_prefetch_test_steps(build_arm_game_pak_iwram_load_multiple_prefetch_test_machine(0x0404));
    let prefetched_cycle_counts = execute_three_arm_prefetch_test_steps(build_arm_game_pak_iwram_load_multiple_prefetch_test_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [10, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [9, 3, 6]);
}

#[test]
fn thumb_game_pak_prefetch_banks_future_fetches_from_the_corrected_iwram_load_multiple_body() {
    let baseline_cycle_counts = execute_three_thumb_prefetch_test_steps(build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine(0x0404));
    let prefetched_cycle_counts = execute_three_thumb_prefetch_test_steps(build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [7, 3, 3]);
    assert_eq!(prefetched_cycle_counts, [6, 1, 3]);
}

#[test]
fn arm_multiply_cycle_count_scales_with_the_multiplier_value_width() {
    let mut fast_machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0500;
    write_word(&mut fast_machine, instruction_address, 0xE001_0392);
    fast_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, 7)?;
            register_file.write_register(3, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let fast_step = fast_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fast_step.cycle_count(), 7);
    assert_eq!(fast_machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);

    let mut slow_machine = GbaMachine::new().unwrap();
    write_word(&mut slow_machine, instruction_address, 0xE001_0392);
    slow_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, 7)?;
            register_file.write_register(3, 0x1234_5678)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let slow_step = slow_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(slow_step.cycle_count(), 10);
    assert_eq!(slow_machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x7F6E_5D48);
}

#[test]
fn thumb_multiply_cycle_count_scales_with_the_destination_operand_width() {
    let instruction_address = 0x0200_0600;

    let mut fast_machine = GbaMachine::new().unwrap();
    write_halfword(&mut fast_machine, instruction_address, 0x4351);
    fast_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 7)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let fast_step = fast_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(fast_step.cycle_count(), 4);
    assert_eq!(fast_machine.arm7tdmi_register_file().read_register(1).unwrap(), 7);

    let mut slow_machine = GbaMachine::new().unwrap();
    write_halfword(&mut slow_machine, instruction_address, 0x4351);
    slow_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 0x1234_5678)?;
            register_file.write_register(2, 2)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let slow_step = slow_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(slow_step.cycle_count(), 7);
    assert_eq!(slow_machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x2468_ACF0);
}

#[test]
fn arm_register_shift_cycle_count_includes_the_internal_shift_wait() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0700;
    write_word(&mut machine, instruction_address, 0xE1A0_1210);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 3)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0xE1A0_1210);
    assert_eq!(instruction_step.cycle_count(), 7);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 6);
}

#[test]
fn arm_register_shift_wait_cycles_do_not_apply_when_the_condition_fails() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0710;
    write_word(&mut machine, instruction_address, 0x11A0_1210);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, 3)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0x11A0_1210);
    assert_eq!(instruction_step.cycle_count(), 6);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0);
}

#[test]
fn thumb_register_shift_cycle_count_includes_the_internal_shift_wait() {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0200_0720;
    write_halfword(&mut machine, instruction_address, 0x4091);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(1, 3)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), instruction_address);
    assert_eq!(instruction_step.opcode_bits(), 0x0000_4091);
    assert_eq!(instruction_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 6);
}

#[test]
fn game_pak_prefetch_converts_the_current_arm_fetch_after_a_short_register_shift_wait() {
    let baseline_cycle_count = build_arm_game_pak_register_shift_prefetch_test_machine(0x0414)
        .execute_next_arm7tdmi_instruction()
        .unwrap()
        .cycle_count();
    let prefetched_cycle_count = build_arm_game_pak_register_shift_prefetch_test_machine(0x4414)
        .execute_next_arm7tdmi_instruction()
        .unwrap()
        .cycle_count();

    assert_eq!(baseline_cycle_count, 7);
    assert_eq!(prefetched_cycle_count, 5);
}

#[test]
fn game_pak_prefetch_partially_hides_the_following_arm_fetch_after_a_short_register_shift_wait() {
    let baseline_cycle_counts = execute_two_arm_prefetch_test_steps(build_arm_game_pak_register_shift_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_two_arm_prefetch_test_steps(build_arm_game_pak_register_shift_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [7, 4]);
    assert_eq!(prefetched_cycle_counts, [5, 2]);
}

#[test]
fn game_pak_prefetch_can_partially_hide_the_second_future_arm_fetch_after_a_rom_multiply_wait() {
    let baseline_cycle_counts = execute_three_arm_prefetch_test_steps(build_arm_game_pak_multiply_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_three_arm_prefetch_test_steps(build_arm_game_pak_multiply_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [10, 4, 4]);
    assert_eq!(prefetched_cycle_counts, [8, 1, 2]);
}

fn write_halfword(
    machine: &mut GbaMachine,
    address: u32,
    value: u16,
) {
    let [lower_byte, upper_byte] = value.to_le_bytes();
    machine.memory_map.write_u8(address, lower_byte).unwrap();
    machine.memory_map.write_u8(address + 1, upper_byte).unwrap();
}

fn write_word(
    machine: &mut GbaMachine,
    address: u32,
    value: u32,
) {
    let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
    machine.memory_map.write_u8(address, byte_0).unwrap();
    machine.memory_map.write_u8(address + 1, byte_1).unwrap();
    machine.memory_map.write_u8(address + 2, byte_2).unwrap();
    machine.memory_map.write_u8(address + 3, byte_3).unwrap();
}

fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
    let mut rom_bytes = vec![0u8; rom_byte_count];

    rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_002Eu32.to_le_bytes());
    rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
    rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
    rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
    rom_bytes[0x00B2] = 0x96;
    rom_bytes[0x00B3] = 0x00;
    rom_bytes[0x00B4] = 0x00;
    rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
    rom_bytes[0x00BC] = 3;
    rom_bytes[0x00BD] = compute_header_complement_check(&rom_bytes);

    rom_bytes
}

fn compute_header_complement_check(rom_bytes: &[u8]) -> u8 {
    let header_sum = rom_bytes[0x00A0..=0x00BC]
        .iter()
        .fold(0u8, |running_sum, header_byte| running_sum.wrapping_add(*header_byte));

    0u8.wrapping_sub(header_sum).wrapping_sub(0x19)
}

fn build_arm_game_pak_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0200_0300;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE590_1000u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_2002u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0x1234_5678);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_thumb_game_pak_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0200_0300;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0002].copy_from_slice(&0x6801u16.to_le_bytes());
    rom_bytes[0x0002..0x0004].copy_from_slice(&0x2202u16.to_le_bytes());
    rom_bytes[0x0004..0x0006].copy_from_slice(&0x2303u16.to_le_bytes());
    rom_bytes[0x0006..0x0008].copy_from_slice(&0x2404u16.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0xCAFE_BABE);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE001_0392u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_2002u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(2, 2)?;
            register_file.write_register(3, 0x1234_5678)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE59F_1000u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_2002u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0x1234_5678u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8))
        .unwrap();

    machine
}

fn build_arm_game_pak_load_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let target_instruction_address: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE590_F000u32.to_le_bytes());
    rom_bytes[0x0020..0x0024].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, target_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE1A0_1210u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_1001u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, 3)?;
            register_file.write_register(2, 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_iwram_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE8B0_0006u32.to_le_bytes());
    rom_bytes[0x0004..0x0008].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xE3A0_4004u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0x1111_2222);
    write_word(&mut machine, data_address + 4, 0x3333_4444);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_thumb_game_pak_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0002].copy_from_slice(&0x4901u16.to_le_bytes());
    rom_bytes[0x0002..0x0004].copy_from_slice(&0x2202u16.to_le_bytes());
    rom_bytes[0x0008..0x000C].copy_from_slice(&0xCAFE_BABEu32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

fn build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let target_instruction_address: u32 = 0x0800_0020;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0004].copy_from_slice(&0xE8B0_8002u32.to_le_bytes());
    rom_bytes[0x0020..0x0024].copy_from_slice(&0xE3A0_3003u32.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0xAAAA_0001);
    write_word(&mut machine, data_address + 4, target_instruction_address);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 8)
        })
        .unwrap();

    machine
}

fn build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0002].copy_from_slice(&0xC806u16.to_le_bytes());
    rom_bytes[0x0002..0x0004].copy_from_slice(&0x2303u16.to_le_bytes());
    rom_bytes[0x0004..0x0006].copy_from_slice(&0x2404u16.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0x1111_2222);
    write_word(&mut machine, data_address + 4, 0x3333_4444);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(0, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

fn build_thumb_game_pak_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let instruction_address = 0x0800_0000;
    let data_address = 0x0300_0100;
    let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
    rom_bytes[0x0000..0x0002].copy_from_slice(&0xBD01u16.to_le_bytes());
    rom_bytes[0x0020..0x0022].copy_from_slice(&0x2105u16.to_le_bytes());
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();
    write_word(&mut machine, data_address, 0xCAFE_BABEu32);
    write_word(&mut machine, data_address + 4, 0x0800_0021u32);
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), waitcnt)?;
            Ok(())
        })
        .unwrap();
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            register_file.apply_cpsr(program_status_register)?;
            register_file.write_register(13, data_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, instruction_address + 4)
        })
        .unwrap();

    machine
}

fn execute_two_arm_prefetch_test_steps(mut machine: GbaMachine) -> [u32; 2] {
    [
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
    ]
}

fn execute_two_thumb_prefetch_test_steps(mut machine: GbaMachine) -> [u32; 2] {
    [
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
    ]
}

fn execute_three_arm_prefetch_test_steps(mut machine: GbaMachine) -> [u32; 3] {
    [
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
    ]
}

fn execute_four_thumb_prefetch_test_steps(mut machine: GbaMachine) -> [u32; 4] {
    [
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
    ]
}

fn execute_three_thumb_prefetch_test_steps(mut machine: GbaMachine) -> [u32; 3] {
    [
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
        machine
            .execute_next_arm7tdmi_instruction()
            .unwrap()
            .cycle_count(),
    ]
}
