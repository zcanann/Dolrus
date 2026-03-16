use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};
use emulation_gba_io::GBA_IO_REGISTER_WAITCNT_OFFSET;

use super::super::GbaMachine;
use super::execution_test_support::{
    build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine, build_arm_game_pak_program_counter_load_prefetch_test_machine,
    build_arm_game_pak_status_restoring_immediate_program_counter_control_transfer_test_machine,
    build_arm_game_pak_status_restoring_register_move_program_counter_control_transfer_test_machine, build_test_cartridge_rom, write_halfword, write_word,
};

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
fn arm_game_pak_single_data_transfer_program_counter_load_refills_the_arm_pipeline_using_waitcnt_cycles() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE590_F000, 0x0800_0020, false, 0x0414),
        0xE590_F000,
        18,
        0x0300_0100,
        0x0800_0020,
        4,
    );
}

#[test]
fn arm_game_pak_halfword_program_counter_load_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0B0, 0x0000_0020, false, 0x0414),
        0xE1D0_F0B0,
        10,
        0x0300_0100,
        0x0000_0020,
        1,
    );
}

#[test]
fn arm_game_pak_signed_byte_program_counter_load_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0D0, 0x0000_0020, false, 0x0414),
        0xE1D0_F0D0,
        10,
        0x0300_0100,
        0x0000_0020,
        1,
    );
}

#[test]
fn arm_game_pak_signed_halfword_program_counter_load_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1D0_F0F0, 0x0000_0020, false, 0x0414),
        0xE1D0_F0F0,
        10,
        0x0300_0100,
        0x0000_0020,
        1,
    );
}

#[test]
fn arm_game_pak_single_data_transfer_program_counter_load_with_writeback_refills_the_arm_pipeline_using_waitcnt_cycles() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_program_counter_load_prefetch_test_machine(0xE5B0_F004, 0x0800_0020, true, 0x0414),
        0xE5B0_F004,
        18,
        0x0300_0104,
        0x0800_0020,
        4,
    );
}

#[test]
fn arm_game_pak_halfword_program_counter_load_with_writeback_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0B4, 0x0000_0020, true, 0x0414),
        0xE1F0_F0B4,
        10,
        0x0300_0104,
        0x0000_0020,
        1,
    );
}

#[test]
fn arm_game_pak_signed_byte_program_counter_load_with_writeback_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0D4, 0x0000_0020, true, 0x0414),
        0xE1F0_F0D4,
        10,
        0x0300_0104,
        0x0000_0020,
        1,
    );
}

#[test]
fn arm_game_pak_signed_halfword_program_counter_load_with_writeback_refills_the_bios_pipeline_using_the_loaded_target_address() {
    assert_arm_program_counter_load_control_transfer_refill(
        build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine(0xE1F0_F0F4, 0x0000_0020, true, 0x0414),
        0xE1F0_F0F4,
        10,
        0x0300_0104,
        0x0000_0020,
        1,
    );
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
fn arm_game_pak_status_restoring_register_move_program_counter_control_transfer_refills_the_thumb_pipeline_using_the_restored_execution_mode() {
    assert_arm_status_restoring_program_counter_control_transfer_refill(
        build_arm_game_pak_status_restoring_register_move_program_counter_control_transfer_test_machine(0x0414),
        0xE1B0_F002,
        12,
        0x0800_0020,
        2,
    );
}

#[test]
fn arm_game_pak_status_restoring_immediate_program_counter_control_transfer_refills_the_thumb_pipeline_using_the_restored_execution_mode() {
    assert_arm_status_restoring_program_counter_control_transfer_refill(
        build_arm_game_pak_status_restoring_immediate_program_counter_control_transfer_test_machine(0x0414),
        0xE3B0_F001,
        8,
        0x0000_0000,
        1,
    );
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

fn assert_arm_program_counter_load_control_transfer_refill(
    mut machine: GbaMachine,
    opcode_bits: u32,
    load_cycle_count: u32,
    expected_base_register_value: u32,
    target_instruction_address: u32,
    target_cycle_count: u32,
) {
    let load_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(load_step.instruction_address(), 0x0800_0000);
    assert_eq!(load_step.opcode_bits(), opcode_bits);
    assert_eq!(load_step.cycle_count(), load_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), expected_base_register_value);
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
    assert_eq!(target_step.cycle_count(), target_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
}

fn assert_arm_status_restoring_program_counter_control_transfer_refill(
    mut machine: GbaMachine,
    opcode_bits: u32,
    control_transfer_cycle_count: u32,
    target_instruction_address: u32,
    target_cycle_count: u32,
) {
    let expected_program_status_register = machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let control_transfer_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(control_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(control_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(control_transfer_step.opcode_bits(), opcode_bits);
    assert_eq!(control_transfer_step.cycle_count(), control_transfer_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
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
    assert_eq!(target_step.opcode_bits(), 0x0000_2505);
    assert_eq!(target_step.cycle_count(), target_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
}
