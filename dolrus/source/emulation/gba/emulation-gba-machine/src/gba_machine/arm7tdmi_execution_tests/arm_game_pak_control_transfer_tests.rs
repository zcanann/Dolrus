use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};
use emulation_gba_io::GBA_IO_REGISTER_WAITCNT_OFFSET;

use super::super::GbaMachine;
use super::control_transfer_test_assertions::{
    assert_arm_condition_failed_program_counter_load_fallthrough, assert_arm_condition_failed_program_counter_write_fallthrough,
    assert_arm_condition_failed_status_restoring_program_counter_load_fallthrough,
    assert_arm_condition_failed_status_restoring_program_counter_write_fallthrough, assert_arm_program_counter_load_control_transfer_refill,
    assert_arm_single_control_transfer_refill, assert_arm_status_restoring_program_counter_control_transfer_refill,
};
use super::execution_test_support::{
    ArmGamePakPrefetchControlTransferScenario, GamePakPrefetchTargetOpcode, build_arm_game_pak_condition_failed_branch_direct_test_machine,
    build_arm_game_pak_condition_failed_branch_exchange_direct_test_machine, build_arm_game_pak_condition_failed_branch_with_link_direct_test_machine,
    build_arm_game_pak_condition_failed_halfword_load_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_direct_test_machine,
    build_arm_game_pak_condition_failed_immediate_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_load_multiple_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_writeback_direct_test_machine,
    build_arm_game_pak_condition_failed_register_move_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_direct_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_direct_test_machine,
    build_arm_game_pak_condition_failed_special_load_multiple_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_direct_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_direct_test_machine, build_arm_game_pak_control_transfer_test_machine,
    build_arm_game_pak_mode_three_program_counter_load_prefetch_test_machine, build_arm_game_pak_program_counter_load_prefetch_test_machine,
    build_arm_game_pak_status_restoring_immediate_program_counter_control_transfer_test_machine,
    build_arm_game_pak_status_restoring_register_move_program_counter_control_transfer_test_machine, build_test_cartridge_rom, write_word,
};
use super::game_pak_prefetch_test_support::{ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO, ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO};

const EMPTY_REGISTER_WRITES: &[(usize, u32)] = &[];
const EMPTY_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[];
const BASE_REGISTER_UNCHANGED_EXPECTATIONS: &[(usize, u32)] = &[(2, 0x0300_0100)];
const LOAD_MULTIPLE_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(2, 0x0300_0100), (3, 0)];

const ARM_BRANCH_WITH_LINK_DIRECT_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> = ArmGamePakPrefetchControlTransferScenario {
    control_transfer_opcode: 0xEB00_0006,
    target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_5005),
    register_writes: EMPTY_REGISTER_WRITES,
};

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
fn arm_game_pak_branch_with_link_control_transfer_refills_the_arm_pipeline_using_waitcnt_cycles() {
    assert_arm_single_control_transfer_refill(
        build_arm_game_pak_control_transfer_test_machine(0x0414, ARM_BRANCH_WITH_LINK_DIRECT_SCENARIO),
        0xEB00_0006,
        16,
        ArmExecutionMode::Arm,
        0x0800_0028,
        Some(0x0800_0004),
        ArmExecutionMode::Arm,
        0x0800_0020,
        0xE3A0_5005,
        4,
        5,
        5,
    );
}

#[test]
fn arm_game_pak_register_move_program_counter_control_transfer_refills_the_arm_pipeline_using_the_register_target_address() {
    assert_arm_single_control_transfer_refill(
        build_arm_game_pak_control_transfer_test_machine(0x0414, ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO),
        0xE1A0_F002,
        16,
        ArmExecutionMode::Arm,
        0x0800_0028,
        None,
        ArmExecutionMode::Arm,
        0x0800_0020,
        0xE3A0_6006,
        4,
        6,
        6,
    );
}

#[test]
fn arm_game_pak_branch_exchange_control_transfer_refills_the_thumb_pipeline_using_the_target_execution_mode() {
    assert_arm_single_control_transfer_refill(
        build_arm_game_pak_control_transfer_test_machine(0x0414, ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO),
        0xE12F_FF13,
        12,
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
fn arm_game_pak_condition_failed_branch_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_branch_direct_test_machine(0x0414),
        0x1A00_0005,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_branch_with_link_falls_through_without_updating_the_link_register() {
    assert_arm_condition_failed_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_branch_with_link_direct_test_machine(0x0414),
        0x1B00_0005,
        6,
        &[(ARM_LINK_REGISTER_INDEX, 0x1234_5678)],
    );
}

#[test]
fn arm_game_pak_condition_failed_branch_exchange_falls_through_without_switching_execution_mode() {
    assert_arm_condition_failed_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_branch_exchange_direct_test_machine(0x0414),
        0x112F_FF13,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_register_move_program_counter_write_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_register_move_program_counter_direct_test_machine(0x0414),
        0x11A0_F002,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_immediate_program_counter_write_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_immediate_program_counter_direct_test_machine(0x0414),
        0x128F_F014,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_status_restoring_register_move_program_counter_write_falls_through_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_direct_test_machine(0x0414),
        0x11B0_F002,
        6,
    );
}

#[test]
fn arm_game_pak_condition_failed_status_restoring_immediate_program_counter_write_falls_through_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_write_fallthrough(
        build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_direct_test_machine(0x0414),
        0x13B0_F021,
        6,
    );
}

#[test]
fn arm_game_pak_condition_failed_single_data_transfer_program_counter_load_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_load_program_counter_direct_test_machine(0x0414),
        0x1592_F000,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_single_data_transfer_program_counter_load_with_writeback_falls_through_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_load_program_counter_writeback_direct_test_machine(0x0414),
        0x15B2_F004,
        6,
        BASE_REGISTER_UNCHANGED_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_halfword_program_counter_load_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_halfword_load_program_counter_direct_test_machine(0x0414),
        0x11D2_F0B0,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_halfword_program_counter_load_with_writeback_falls_through_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_direct_test_machine(0x0414),
        0x11F2_F0B4,
        6,
        BASE_REGISTER_UNCHANGED_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_signed_byte_program_counter_load_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_signed_byte_load_program_counter_direct_test_machine(0x0414),
        0x11D2_F0D0,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_signed_byte_program_counter_load_with_writeback_falls_through_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_direct_test_machine(0x0414),
        0x11F2_F0D4,
        6,
        BASE_REGISTER_UNCHANGED_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_signed_halfword_program_counter_load_falls_through_without_a_pipeline_refill() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_direct_test_machine(0x0414),
        0x11D2_F0F0,
        6,
        EMPTY_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_signed_halfword_program_counter_load_with_writeback_falls_through_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_direct_test_machine(0x0414),
        0x11F2_F0F4,
        6,
        BASE_REGISTER_UNCHANGED_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_load_multiple_program_counter_write_falls_through_without_loading_registers() {
    assert_arm_condition_failed_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_load_multiple_program_counter_direct_test_machine(0x0414),
        0x18B2_8008,
        6,
        LOAD_MULTIPLE_REGISTER_EXPECTATIONS,
    );
}

#[test]
fn arm_game_pak_condition_failed_status_restoring_load_multiple_program_counter_write_falls_through_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_load_fallthrough(
        build_arm_game_pak_condition_failed_special_load_multiple_program_counter_direct_test_machine(0x0414),
        0x18D2_8008,
        6,
        LOAD_MULTIPLE_REGISTER_EXPECTATIONS,
    );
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
