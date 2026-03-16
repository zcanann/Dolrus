use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_io::GBA_IO_REGISTER_WAITCNT_OFFSET;

use super::super::GbaMachine;
use super::control_transfer_test_assertions::{assert_thumb_condition_failed_branch_fallthrough, assert_thumb_single_control_transfer_refill};
use super::execution_test_support::{
    GamePakPrefetchTargetOpcode, ThumbGamePakPrefetchControlTransferScenario, build_test_cartridge_rom,
    build_thumb_game_pak_condition_failed_branch_direct_test_machine, build_thumb_game_pak_control_transfer_test_machine, write_halfword,
};
use super::game_pak_prefetch_test_support::{THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO};

const EMPTY_REGISTER_WRITES: &[(usize, u32)] = &[];
const THUMB_BRANCH_DIRECT_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xE00E];
const THUMB_BRANCH_WITH_LINK_DIRECT_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xF000, 0xF80E];

const THUMB_BRANCH_DIRECT_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_BRANCH_DIRECT_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
    register_writes: EMPTY_REGISTER_WRITES,
};
const THUMB_BRANCH_WITH_LINK_DIRECT_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_BRANCH_WITH_LINK_DIRECT_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
    register_writes: EMPTY_REGISTER_WRITES,
};

#[test]
fn thumb_game_pak_branch_control_transfer_refills_the_thumb_pipeline_using_waitcnt_cycles() {
    assert_thumb_single_control_transfer_refill(
        build_thumb_game_pak_control_transfer_test_machine(0x0414, THUMB_BRANCH_DIRECT_SCENARIO),
        0x0000_E00E,
        10,
        ArmExecutionMode::Thumb,
        0x0800_0024,
        None,
        ArmExecutionMode::Thumb,
        0x0800_0020,
        0x0000_2505,
        2,
        5,
        5,
    );
}

#[test]
fn thumb_game_pak_branch_with_link_control_transfer_refills_the_thumb_pipeline_using_waitcnt_cycles() {
    let mut machine = build_thumb_game_pak_control_transfer_test_machine(0x0414, THUMB_BRANCH_WITH_LINK_DIRECT_SCENARIO);

    let branch_prefix_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_prefix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(branch_prefix_step.instruction_address(), 0x0800_0000);
    assert_eq!(branch_prefix_step.opcode_bits(), 0x0000_F000);
    assert_eq!(branch_prefix_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(14).unwrap(), 0x0800_0004);

    let branch_suffix_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_suffix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(branch_suffix_step.instruction_address(), 0x0800_0002);
    assert_eq!(branch_suffix_step.opcode_bits(), 0x0000_F80E);
    assert_eq!(branch_suffix_step.cycle_count(), 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(14).unwrap(), 0x0800_0005);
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
        0x0800_0024
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(target_step.instruction_address(), 0x0800_0020);
    assert_eq!(target_step.opcode_bits(), 0x0000_2606);
    assert_eq!(target_step.cycle_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
}

#[test]
fn thumb_game_pak_high_register_move_program_counter_control_transfer_refills_the_thumb_pipeline_using_the_register_target_address() {
    assert_thumb_single_control_transfer_refill(
        build_thumb_game_pak_control_transfer_test_machine(0x0414, THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        0x0000_46C7,
        10,
        ArmExecutionMode::Thumb,
        0x0800_0024,
        None,
        ArmExecutionMode::Thumb,
        0x0800_0020,
        0x0000_2606,
        2,
        6,
        6,
    );
}

#[test]
fn thumb_game_pak_branch_exchange_control_transfer_refills_the_arm_pipeline_using_the_target_execution_mode() {
    assert_thumb_single_control_transfer_refill(
        build_thumb_game_pak_control_transfer_test_machine(0x0414, THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO),
        0x0000_4718,
        14,
        ArmExecutionMode::Arm,
        0x0800_0028,
        None,
        ArmExecutionMode::Arm,
        0x0800_0020,
        0xE3A0_4004,
        4,
        4,
        4,
    );
}

#[test]
fn thumb_game_pak_condition_failed_branch_falls_through_without_a_pipeline_refill() {
    assert_thumb_condition_failed_branch_fallthrough(build_thumb_game_pak_condition_failed_branch_direct_test_machine(0x0414), 0x0000_D10D, 4);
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
