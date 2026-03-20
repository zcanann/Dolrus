use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::super::GbaMachine;
use super::super::game_pak_test_machine_builder::{configure_thumb_execution_mode, no_register_file_setup, skip_bios_load};
use super::super::{
    ArmGamePakPrefetchControlTransferScenario, GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
    GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GamePakPrefetchTargetOpcode, ThumbGamePakPrefetchControlTransferScenario, write_game_pak_prefetch_target_opcode, write_halfwords,
};
use super::{build_game_pak_prefetch_test_machine_with_rom_setup, build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine};

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0020,
        &[0x2105],
        &[0xBD01],
        &[0xCAFE_BABE, 0x0A00_0021],
        13,
        0,
        &[],
    )
}

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0020,
        &[0x2105],
        &[0xBD01],
        &[0xCAFE_BABE, 0x0C00_0021],
        13,
        0,
        &[],
    )
}

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        scenario,
    )
}

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        scenario,
    )
}

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_load_multiple_branch_exchange_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0A00_0020,
    )
}

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_load_multiple_branch_exchange_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0C00_0020,
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_load_multiple_branch_exchange_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8B0_00FE,
        0x0A00_0021,
        no_register_file_setup,
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_load_multiple_branch_exchange_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8B0_00FE,
        0x0C00_0021,
        no_register_file_setup,
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_special_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_load_multiple_branch_exchange_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8F0_00FE,
        0x0A00_0021,
        |register_file| register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor),
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_special_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_load_multiple_branch_exchange_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8F0_00FE,
        0x0C00_0021,
        |register_file| register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor),
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_program_counter_load_prefetch_test_machine(
    opcode: u32,
    writeback: bool,
    waitcnt: u16,
) -> GbaMachine {
    build_arm_game_pak_rom_boundary_program_counter_load_test_machine(
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        opcode,
        writeback,
        waitcnt,
        0x0A00_0020,
        Some(GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003)),
        None,
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_program_counter_load_prefetch_test_machine(
    opcode: u32,
    writeback: bool,
    waitcnt: u16,
) -> GbaMachine {
    build_arm_game_pak_rom_boundary_program_counter_load_test_machine(
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        opcode,
        writeback,
        waitcnt,
        0x0C00_0020,
        Some(GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003)),
        None,
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(
    opcode: u32,
    writeback: bool,
    waitcnt: u16,
) -> GbaMachine {
    build_arm_game_pak_rom_boundary_program_counter_load_test_machine(
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        opcode,
        writeback,
        waitcnt,
        0x0000_0020,
        None,
        Some(0xE3A0_3003),
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_mode_three_program_counter_load_prefetch_test_machine(
    opcode: u32,
    writeback: bool,
    waitcnt: u16,
) -> GbaMachine {
    build_arm_game_pak_rom_boundary_program_counter_load_test_machine(
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        opcode,
        writeback,
        waitcnt,
        0x0000_0020,
        None,
        Some(0xE3A0_3003),
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_arm_game_pak_rom_boundary_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        scenario,
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_arm_game_pak_rom_boundary_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        scenario,
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_status_restoring_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE1B0_F002,
        &[(2, 0x0A00_0021)],
        Some(GamePakPrefetchTargetOpcode::Thumb(0x2505)),
        None,
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_status_restoring_immediate_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE3B0_F001,
        &[],
        None,
        Some(0x2505),
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_status_restoring_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE1B0_F002,
        &[(2, 0x0C00_0021)],
        Some(GamePakPrefetchTargetOpcode::Thumb(0x2505)),
        None,
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_status_restoring_immediate_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE3B0_F001,
        &[],
        None,
        Some(0x2505),
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8B0_8002,
        [0xAAAA_0001, 0x0A00_0020],
        GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003),
        false,
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8B0_8002,
        [0xAAAA_0001, 0x0C00_0020],
        GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003),
        false,
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8D0_8002,
        [0xBBBB_0002, 0x0A00_0021],
        GamePakPrefetchTargetOpcode::Thumb(0x2207),
        true,
    )
}

pub(crate) fn build_arm_game_pak_rom0_to_rom1_empty_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8D0_0000,
        [0x0A00_0021, 0],
        GamePakPrefetchTargetOpcode::Thumb(0x2207),
        true,
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8D0_8002,
        [0xBBBB_0002, 0x0C00_0021],
        GamePakPrefetchTargetOpcode::Thumb(0x2207),
        true,
    )
}

pub(crate) fn build_arm_game_pak_rom1_to_rom2_empty_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8D0_0000,
        [0x0C00_0021, 0],
        GamePakPrefetchTargetOpcode::Thumb(0x2207),
        true,
    )
}

fn build_thumb_game_pak_rom_boundary_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    let ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes,
        target_opcode,
        register_writes,
    } = scenario;

    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        4,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, 0x01FF_FFFC, control_transfer_opcodes);
            write_game_pak_prefetch_target_opcode(rom_bytes, target_opcode);
        },
        skip_bios_load,
        &[],
        register_writes,
        configure_thumb_execution_mode,
    )
}

fn build_thumb_game_pak_rom_boundary_load_multiple_branch_exchange_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    branch_target_address: u32,
) -> GbaMachine {
    let data_writes = [
        (0x0300_0100, 0x1111_1111),
        (0x0300_0104, 0x2222_2222),
        (0x0300_0108, branch_target_address),
        (0x0300_010C, 0x4444_4444),
        (0x0300_0110, 0x5555_5555),
        (0x0300_0114, 0x6666_6666),
        (0x0300_0118, 0x7777_7777),
    ];
    let register_writes = [(0, 0x0300_0100)];

    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        4,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            rom_bytes[0x01FF_FFFC..0x01FF_FFFE].copy_from_slice(&0xC8FEu16.to_le_bytes());
            rom_bytes[0x01FF_FFFE..0x0200_0000].copy_from_slice(&0x4718u16.to_le_bytes());
            write_game_pak_prefetch_target_opcode(rom_bytes, GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004));
        },
        skip_bios_load,
        &data_writes,
        &register_writes,
        configure_thumb_execution_mode,
    )
}

fn build_arm_game_pak_rom_boundary_load_multiple_branch_exchange_prefetch_test_machine<ConfigureRegisterFile>(
    waitcnt: u16,
    instruction_address: u32,
    load_multiple_opcode: u32,
    branch_target_address: u32,
    configure_register_file: ConfigureRegisterFile,
) -> GbaMachine
where
    ConfigureRegisterFile: FnOnce(&mut emulation_arm_core::ArmRegisterFile) -> Result<(), common_errors::DolrusError>,
{
    let data_address = 0x0300_0100;
    let data_writes = [
        (data_address, 0x1111_1111),
        (data_address + 4, 0x2222_2222),
        (data_address + 8, branch_target_address),
        (data_address + 12, 0x4444_4444),
        (data_address + 16, 0x5555_5555),
        (data_address + 20, 0x6666_6666),
        (data_address + 24, 0x7777_7777),
    ];
    let register_writes = [(0, data_address)];

    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        8,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&load_multiple_opcode.to_le_bytes());
            rom_bytes[0x01FF_FFFC..0x0200_0000].copy_from_slice(&0xE12F_FF13u32.to_le_bytes());
            write_game_pak_prefetch_target_opcode(rom_bytes, GamePakPrefetchTargetOpcode::Thumb(0x2505));
        },
        skip_bios_load,
        &data_writes,
        &register_writes,
        configure_register_file,
    )
}

fn build_arm_game_pak_rom_boundary_program_counter_load_test_machine(
    instruction_address: u32,
    opcode: u32,
    writeback: bool,
    waitcnt: u16,
    loaded_value: u32,
    game_pak_target_opcode: Option<GamePakPrefetchTargetOpcode>,
    bios_target_opcode: Option<u32>,
) -> GbaMachine {
    let data_address = 0x0300_0100;
    let data_write_address = data_address + if writeback { 4 } else { 0 };
    let data_writes = [(data_write_address, loaded_value)];
    let register_writes = [(0, data_address)];

    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        8,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&opcode.to_le_bytes());
            if let Some(target_opcode) = game_pak_target_opcode {
                write_game_pak_prefetch_target_opcode(rom_bytes, target_opcode);
            }
        },
        |bios_bytes| {
            if let Some(target_opcode) = bios_target_opcode {
                bios_bytes[0x0020..0x0024].copy_from_slice(&target_opcode.to_le_bytes());
                true
            } else {
                false
            }
        },
        &data_writes,
        &register_writes,
        no_register_file_setup,
    )
}

fn build_arm_game_pak_rom_boundary_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        8,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&scenario.control_transfer_opcode.to_le_bytes());
            write_game_pak_prefetch_target_opcode(rom_bytes, scenario.target_opcode);
        },
        skip_bios_load,
        &[],
        scenario.register_writes,
        no_register_file_setup,
    )
}

fn build_arm_game_pak_rom_boundary_block_transfer_program_counter_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    instruction_opcode: u32,
    loaded_words: [u32; 2],
    target_opcode: GamePakPrefetchTargetOpcode,
    restore_thumb_state: bool,
) -> GbaMachine {
    let data_address = 0x0300_0100;
    let data_writes = [
        (data_address, loaded_words[0]),
        (data_address + 4, loaded_words[1]),
    ];
    let register_writes = [(0, data_address)];

    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        8,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_game_pak_prefetch_target_opcode(rom_bytes, target_opcode);
            rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&instruction_opcode.to_le_bytes());
        },
        skip_bios_load,
        &data_writes,
        &register_writes,
        |register_file| {
            if restore_thumb_state {
                register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
                let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
                saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
                saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
                register_file.set_saved_program_status_register(saved_program_status_register)?;
            }
            Ok(())
        },
    )
}

fn build_arm_game_pak_rom_boundary_status_restoring_data_processing_program_counter_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    opcode: u32,
    register_writes: &[(usize, u32)],
    game_pak_target_opcode: Option<GamePakPrefetchTargetOpcode>,
    bios_target_opcode: Option<u16>,
) -> GbaMachine {
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        8,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&opcode.to_le_bytes());
            if let Some(target_opcode) = game_pak_target_opcode {
                write_game_pak_prefetch_target_opcode(rom_bytes, target_opcode);
            }
        },
        |bios_bytes| {
            if let Some(target_opcode) = bios_target_opcode {
                bios_bytes[0x0000..0x0002].copy_from_slice(&target_opcode.to_le_bytes());
                true
            } else {
                false
            }
        },
        &[],
        register_writes,
        |register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;

            let mut current_program_status_register = register_file.program_status_register();
            current_program_status_register.set_zero(true);
            current_program_status_register.set_overflow(true);
            register_file.apply_cpsr(current_program_status_register)?;

            let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
            saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
            saved_program_status_register.set_carry(true);
            register_file.set_saved_program_status_register(saved_program_status_register)?;

            Ok(())
        },
    )
}
