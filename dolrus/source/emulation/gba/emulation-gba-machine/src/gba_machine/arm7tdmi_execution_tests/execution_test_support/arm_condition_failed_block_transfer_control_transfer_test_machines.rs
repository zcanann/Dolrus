use common_errors::DolrusError;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};

use super::super::super::GbaMachine;
use super::{
    ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE, GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
    GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GamePakPrefetchTargetOpcode, build_test_cartridge_rom,
    write_game_pak_prefetch_target_opcode, write_waitcnt, write_word,
};

const SOURCE_DATA_ADDRESS: u32 = 0x0200_0300;
const SOURCE_DATA_VALUE: u32 = 0xCAFE_BABE;
const CONDITION_FAILED_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS: u32 = 0x18B0_00FE;
const CONDITION_FAILED_EMPTY_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS: u32 = 0x18B0_0000;
const CONDITION_FAILED_SPECIAL_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS: u32 = 0x18F0_00FE;
const CONDITION_FAILED_EMPTY_SPECIAL_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS: u32 = 0x18F0_0000;
const BRANCH_EXCHANGE_OPCODE_BITS: u32 = 0xE12F_FF13;
const SAME_BANK_BRANCH_TARGET_ADDRESS: u32 = 0x0800_0021;
const ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS: u32 = 0x0A00_0021;
const ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS: u32 = 0x0C00_0021;

pub(in super::super) fn build_arm_game_pak_condition_failed_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        CONDITION_FAILED_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        SAME_BANK_BRANCH_TARGET_ADDRESS,
        no_additional_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_special_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        CONDITION_FAILED_SPECIAL_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        SAME_BANK_BRANCH_TARGET_ADDRESS,
        configure_special_condition_failed_branch_exchange_register_file,
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_empty_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        CONDITION_FAILED_EMPTY_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        SAME_BANK_BRANCH_TARGET_ADDRESS,
        no_additional_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_empty_special_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        CONDITION_FAILED_EMPTY_SPECIAL_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        SAME_BANK_BRANCH_TARGET_ADDRESS,
        configure_special_condition_failed_branch_exchange_register_file,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS,
        no_additional_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_special_load_multiple_branch_exchange_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_SPECIAL_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS,
        configure_special_condition_failed_branch_exchange_register_file,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_empty_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_EMPTY_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS,
        no_additional_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_empty_special_load_multiple_branch_exchange_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_EMPTY_SPECIAL_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS,
        configure_special_condition_failed_branch_exchange_register_file,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS,
        no_additional_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_special_load_multiple_branch_exchange_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_SPECIAL_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS,
        configure_special_condition_failed_branch_exchange_register_file,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_empty_load_multiple_branch_exchange_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_EMPTY_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS,
        no_additional_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_empty_special_load_multiple_branch_exchange_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_EMPTY_SPECIAL_LOAD_MULTIPLE_BRANCH_EXCHANGE_OPCODE_BITS,
        ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS,
        configure_special_condition_failed_branch_exchange_register_file,
    )
}

fn build_arm_game_pak_condition_failed_block_transfer_branch_exchange_test_machine<ConfigureRegisterFile>(
    waitcnt: u16,
    rom_byte_count: usize,
    source_instruction_address: u32,
    condition_failed_opcode_bits: u32,
    branch_target_address: u32,
    configure_register_file: ConfigureRegisterFile,
) -> GbaMachine
where
    ConfigureRegisterFile: FnOnce(&mut ArmRegisterFile) -> Result<(), DolrusError>,
{
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    let source_offset = source_instruction_address.wrapping_sub(GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS) as usize % rom_byte_count;

    rom_bytes[source_offset..source_offset + 4].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[source_offset + 4..source_offset + 8].copy_from_slice(&condition_failed_opcode_bits.to_le_bytes());
    rom_bytes[source_offset + 8..source_offset + 12].copy_from_slice(&BRANCH_EXCHANGE_OPCODE_BITS.to_le_bytes());
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, GamePakPrefetchTargetOpcode::Thumb(0x2505));
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, SOURCE_DATA_ADDRESS, SOURCE_DATA_VALUE);
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            register_file.apply_cpsr(program_status_register)?;

            configure_register_file(register_file)?;
            register_file.write_register(0, SOURCE_DATA_ADDRESS)?;
            register_file.write_register(3, branch_target_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_instruction_address + 8)
        })
        .unwrap();

    machine
}

fn no_additional_register_file_setup(_: &mut ArmRegisterFile) -> Result<(), DolrusError> {
    Ok(())
}

fn configure_special_condition_failed_branch_exchange_register_file(register_file: &mut ArmRegisterFile) -> Result<(), DolrusError> {
    register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;

    let mut program_status_register = register_file.program_status_register();
    program_status_register.set_overflow(true);
    register_file.apply_cpsr(program_status_register)?;

    let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
    saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
    saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
    saved_program_status_register.set_carry(true);
    register_file.set_saved_program_status_register(saved_program_status_register)
}
