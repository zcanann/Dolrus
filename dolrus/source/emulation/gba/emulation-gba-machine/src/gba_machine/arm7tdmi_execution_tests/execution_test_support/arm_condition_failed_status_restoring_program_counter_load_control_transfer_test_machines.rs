use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister};

use super::super::super::GbaMachine;
use super::{
    ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS,
    GAME_PAK_PREFETCH_SOURCE_DATA_VALUE, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GamePakPrefetchTargetOpcode,
    arm_condition_failed_rom_boundary_test_machine_support::{
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_TARGET_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM1_TO_ROM2_TARGET_INSTRUCTION_ADDRESS,
    },
    build_test_cartridge_rom, write_game_pak_prefetch_target_opcode, write_waitcnt, write_word,
};

const CONDITION_FAILED_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0x18D2_8008;
const CONDITION_FAILED_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0x18D2_0000;
const BRANCH_EXCHANGE_OPCODE_BITS: u32 = 0xE12F_FF13;
const SAME_BANK_BRANCH_TARGET_ADDRESS: u32 = GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1;
const ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS: u32 = GAME_PAK_PREFETCH_ROM0_TO_ROM1_TARGET_INSTRUCTION_ADDRESS + 1;
const ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS: u32 = GAME_PAK_PREFETCH_ROM1_TO_ROM2_TARGET_INSTRUCTION_ADDRESS + 1;
const WOULD_HAVE_LOADED_REGISTER_VALUE: u32 = 0xBBBB_0003;

pub(in super::super) fn build_arm_game_pak_condition_failed_special_load_multiple_program_counter_branch_exchange_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        CONDITION_FAILED_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        &[
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, WOULD_HAVE_LOADED_REGISTER_VALUE),
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4, SAME_BANK_BRANCH_TARGET_ADDRESS),
        ],
        SAME_BANK_BRANCH_TARGET_ADDRESS,
    )
}

pub(in super::super) fn build_arm_game_pak_condition_failed_empty_special_load_multiple_program_counter_branch_exchange_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_branch_exchange_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        CONDITION_FAILED_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, SAME_BANK_BRANCH_TARGET_ADDRESS)],
        SAME_BANK_BRANCH_TARGET_ADDRESS,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_special_load_multiple_program_counter_branch_exchange_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_branch_exchange_test_machine(
        waitcnt,
        super::GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        super::GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        &[
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, WOULD_HAVE_LOADED_REGISTER_VALUE),
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4, ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS),
        ],
        ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_condition_failed_empty_special_load_multiple_program_counter_branch_exchange_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_branch_exchange_test_machine(
        waitcnt,
        super::GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        super::GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS)],
        ROM0_TO_ROM1_BRANCH_TARGET_ADDRESS,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_special_load_multiple_program_counter_branch_exchange_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_branch_exchange_test_machine(
        waitcnt,
        super::GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        super::GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        &[
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, WOULD_HAVE_LOADED_REGISTER_VALUE),
            (GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS + 4, ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS),
        ],
        ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_condition_failed_empty_special_load_multiple_program_counter_branch_exchange_prefetch_test_machine(
    waitcnt: u16
) -> GbaMachine {
    build_arm_game_pak_condition_failed_status_restoring_program_counter_load_branch_exchange_test_machine(
        waitcnt,
        super::GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        super::GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS - 4,
        CONDITION_FAILED_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        &[(GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS, ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS)],
        ROM1_TO_ROM2_BRANCH_TARGET_ADDRESS,
    )
}

fn build_arm_game_pak_condition_failed_status_restoring_program_counter_load_branch_exchange_test_machine(
    waitcnt: u16,
    rom_byte_count: usize,
    source_instruction_address: u32,
    condition_failed_opcode_bits: u32,
    condition_failed_data_writes: &[(u32, u32)],
    branch_target_address: u32,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
    let source_offset = source_instruction_address.wrapping_sub(GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS) as usize % rom_byte_count;

    rom_bytes[source_offset..source_offset + 4].copy_from_slice(&ARM_GAME_PAK_PREFETCH_SOURCE_OPCODE.to_le_bytes());
    rom_bytes[source_offset + 4..source_offset + 8].copy_from_slice(&condition_failed_opcode_bits.to_le_bytes());
    rom_bytes[source_offset + 8..source_offset + 12].copy_from_slice(&BRANCH_EXCHANGE_OPCODE_BITS.to_le_bytes());
    write_game_pak_prefetch_target_opcode(&mut rom_bytes, GamePakPrefetchTargetOpcode::Thumb(0x2505));
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE);
    for (address, value) in condition_failed_data_writes {
        write_word(&mut machine, *address, *value);
    }
    write_waitcnt(&mut machine, waitcnt);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;

            let mut program_status_register = register_file.program_status_register();
            program_status_register.set_zero(true);
            program_status_register.set_overflow(true);
            register_file.apply_cpsr(program_status_register)?;

            let mut saved_program_status_register = ArmProgramStatusRegister::from_bits(0);
            saved_program_status_register.set_execution_mode(ArmExecutionMode::Thumb);
            saved_program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
            saved_program_status_register.set_carry(true);
            register_file.set_saved_program_status_register(saved_program_status_register)?;

            register_file.write_register(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)?;
            register_file.write_register(2, GAME_PAK_PREFETCH_CONTROL_TRANSFER_DATA_ADDRESS)?;
            register_file.write_register(3, branch_target_address)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, source_instruction_address + 8)
        })
        .unwrap();

    machine
}
