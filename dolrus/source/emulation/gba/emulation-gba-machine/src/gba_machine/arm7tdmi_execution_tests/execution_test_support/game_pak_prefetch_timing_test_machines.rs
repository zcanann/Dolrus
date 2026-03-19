use common_errors::DolrusError;
use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};
use emulation_gba_io::GBA_IO_REGISTER_WAITCNT_OFFSET;

use super::super::super::GbaMachine;
use super::game_pak_test_machine_builder::{
    build_game_pak_test_machine_with_rom_setup, configure_thumb_execution_mode, no_register_file_setup, skip_bios_load,
};
use super::{
    ArmGamePakPrefetchControlTransferScenario, GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
    GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_FINAL_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE,
    GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, GamePakPrefetchTargetOpcode,
    ThumbGamePakPrefetchControlTransferScenario, write_game_pak_prefetch_target_opcode, write_halfwords,
};
use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;

const BLOCK_TRANSFER_TEST_WORDS: [u32; 8] = [
    0x1111_1111,
    0x2222_2222,
    0x3333_3333,
    0x4444_4444,
    0x5555_5555,
    0x6666_6666,
    0x7777_7777,
    0x8888_8888,
];

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;

fn arm_block_transfer_register_mask(register_count: u8) -> u16 {
    let clamped_register_count = register_count.min(8);
    let mut register_mask = 0u16;

    for register_offset in 0..usize::from(clamped_register_count) {
        let register_number = register_offset + 1;
        register_mask |= 1u16 << register_number;
    }

    register_mask
}

fn thumb_block_transfer_register_mask(register_count: u8) -> u8 {
    arm_block_transfer_register_mask(register_count.min(7)) as u8
}

fn write_arm_rom_words(
    rom_bytes: &mut [u8],
    start_offset: usize,
    words: &[u32],
) {
    for (word_index, word) in words.iter().enumerate() {
        let byte_offset = start_offset + (word_index * 4);
        rom_bytes[byte_offset..byte_offset + 4].copy_from_slice(&word.to_le_bytes());
    }
}

fn seed_thumb_game_pak_prefetch_state(
    mut machine: GbaMachine,
    next_instruction_address: u32,
    prefetched_halfword_count: u8,
) -> GbaMachine {
    machine.arm7tdmi_game_pak_prefetch_state = Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(
        next_instruction_address,
        prefetched_halfword_count,
    ));
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;

    machine
}

fn seed_arm_game_pak_prefetch_state(
    mut machine: GbaMachine,
    next_instruction_address: u32,
    prefetched_halfword_count: u8,
) -> GbaMachine {
    machine.arm7tdmi_game_pak_prefetch_state = Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(
        next_instruction_address,
        prefetched_halfword_count,
    ));
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;

    machine
}

fn build_game_pak_prefetch_test_machine_with_rom_setup<ConfigureRom, ConfigureBios, ConfigureRegisterFile>(
    waitcnt: u16,
    instruction_address: u32,
    program_counter_prefetch_offset: u32,
    rom_byte_count: usize,
    configure_rom: ConfigureRom,
    configure_bios: ConfigureBios,
    data_writes: &[(u32, u32)],
    register_writes: &[(usize, u32)],
    configure_register_file: ConfigureRegisterFile,
) -> GbaMachine
where
    ConfigureRom: FnOnce(&mut [u8]),
    ConfigureBios: FnOnce(&mut [u8]) -> bool,
    ConfigureRegisterFile: FnOnce(&mut ArmRegisterFile) -> Result<(), DolrusError>,
{
    build_game_pak_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        program_counter_prefetch_offset,
        rom_byte_count,
        |rom_bytes, _memory_writes| configure_rom(rom_bytes),
        configure_bios,
        data_writes,
        register_writes,
        configure_register_file,
    )
}

pub(in super::super) fn build_arm_game_pak_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0200_0300;
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        8,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(rom_bytes, 0x0000, &[0xE590_1000, 0xE3A0_2002, 0xE3A0_3003]);
        },
        skip_bios_load,
        &[(data_address, 0x1234_5678)],
        &[(0, data_address)],
        no_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0200_0300;
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        8,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(
                rom_bytes,
                0x0000,
                &[
                    0xE590_1000,
                    0xE3A0_2002,
                    0xE590_3000,
                    0xE3A0_4004,
                    0xE3A0_5005,
                    0xE3A0_6006,
                ],
            );
        },
        skip_bios_load,
        &[(data_address, 0x1234_5678)],
        &[(0, data_address)],
        no_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_store_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        8,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(rom_bytes, 0x0000, &[0xE580_1000, 0xE3A0_2002, 0xE3A0_3003]);
        },
        skip_bios_load,
        &[],
        &[(0, waitcnt_address), (1, u32::from(waitcnt))],
        no_register_file_setup,
    )
}

pub(in super::super) fn build_thumb_game_pak_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0200_0300;
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        4,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, 0x0000, &[0x6801, 0x2202, 0x2303, 0x2404]);
        },
        skip_bios_load,
        &[(data_address, 0xCAFE_BABE)],
        &[(0, data_address)],
        configure_thumb_execution_mode,
    )
}

pub(in super::super) fn build_thumb_game_pak_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0200_0300;
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        4,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, 0x0000, &[0x6801, 0x2202, 0x6803, 0x2404, 0x2505, 0x2606, 0x2707, 0x2008]);
        },
        skip_bios_load,
        &[(data_address, 0xCAFE_BABE)],
        &[(0, data_address)],
        configure_thumb_execution_mode,
    )
}

pub(in super::super) fn build_thumb_game_pak_store_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let waitcnt_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET);
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        4,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, 0x0000, &[0x8001, 0x2202, 0x2303, 0x2404]);
        },
        skip_bios_load,
        &[],
        &[(0, waitcnt_address), (1, u32::from(waitcnt))],
        configure_thumb_execution_mode,
    )
}

pub(in super::super) fn build_thumb_game_pak_stale_prefetch_state_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0200_0300;
    let machine = build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        0x0800_0002,
        4,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, 0x0000, &[0x46C0, 0x6801, 0x2202, 0x2303, 0x2404]);
        },
        skip_bios_load,
        &[(data_address, 0xCAFE_BABE)],
        &[(0, data_address)],
        configure_thumb_execution_mode,
    );

    seed_thumb_game_pak_prefetch_state(machine, 0x0800_0006, 4)
}

pub(in super::super) fn build_thumb_game_pak_prefetch_capacity_saturation_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0200_0300;
    let machine = build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        0x0800_0002,
        4,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(
                rom_bytes,
                0x0000,
                &[
                    0x46C0, 0x6801, 0x2202, 0x2303, 0x2404, 0x2505, 0x2606, 0x2707, 0x2008, 0x2109, 0x220A,
                ],
            );
        },
        skip_bios_load,
        &[(data_address, 0xCAFE_BABE)],
        &[(0, data_address)],
        configure_thumb_execution_mode,
    );

    seed_thumb_game_pak_prefetch_state(machine, 0x0800_0002, 7)
}

pub(in super::super) fn build_thumb_game_pak_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        4,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, 0x0000, &[0x4091, 0x2202]);
        },
        skip_bios_load,
        &[],
        &[(1, 3), (2, 1)],
        configure_thumb_execution_mode,
    )
}

pub(in super::super) fn build_thumb_game_pak_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        4,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, 0x0000, &[0x4351, 0x2303, 0x2404]);
        },
        skip_bios_load,
        &[],
        &[(1, 0x1234_5678), (2, 2)],
        configure_thumb_execution_mode,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        &[0x2303, 0x2404, 0x2505],
        &[0x6801, 0x2202],
        &[],
        &[(GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE)],
        &[(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_seeded_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
    let machine = build_thumb_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        &[0x2303, 0x2404, 0x2505, 0x2606],
        &[0x6801, 0x2202],
        &[],
        &[(GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE)],
        &[(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)],
    );

    seed_thumb_game_pak_prefetch_state(machine, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS, 3)
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        &[0x2303, 0x2404, 0x2505],
        &[0x6801, 0x2202],
        &[],
        &[(GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE)],
        &[(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_seeded_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
    let machine = build_thumb_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        &[0x2303, 0x2404, 0x2505, 0x2606],
        &[0x6801, 0x2202],
        &[],
        &[(GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE)],
        &[(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)],
    );

    seed_thumb_game_pak_prefetch_state(machine, GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS, 3)
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        0x09FF_FFFE,
        &[0x2303],
        &[0x2202, 0x4091],
        &[],
        &[],
        &[(1, 3), (2, 1)],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        0x0BFF_FFFE,
        &[0x2303],
        &[0x2202, 0x4091],
        &[],
        &[],
        &[(1, 3), (2, 1)],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        0x09FF_FFFE,
        &[0x2404, 0x2505],
        &[0x2303, 0x4351],
        &[],
        &[],
        &[(1, 0x1234_5678), (2, 2)],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        0x0BFF_FFFE,
        &[0x2404, 0x2505],
        &[0x2303, 0x4351],
        &[],
        &[],
        &[(1, 0x1234_5678), (2, 2)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_3003, 0xE3A0_4004, 0xE3A0_5005],
        0x01FF_FFF8,
        &[0xE590_1000, 0xE3A0_2002],
        &[(GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE)],
        &[(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_seeded_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
    let machine = build_arm_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_3003, 0xE3A0_4004, 0xE3A0_5005],
        0x01FF_FFF8,
        &[0xE590_1000, 0xE3A0_2002],
        &[(GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE)],
        &[(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)],
    );

    seed_arm_game_pak_prefetch_state(machine, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, 4)
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_3003, 0xE3A0_4004, 0xE3A0_5005],
        0x01FF_FFF8,
        &[0xE590_1000, 0xE3A0_2002],
        &[(GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE)],
        &[(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_seeded_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
    let machine = build_arm_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_3003, 0xE3A0_4004, 0xE3A0_5005],
        0x01FF_FFF8,
        &[0xE590_1000, 0xE3A0_2002],
        &[(GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE)],
        &[(0, GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS)],
    );

    seed_arm_game_pak_prefetch_state(machine, GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, 4)
}

fn build_arm_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    source_setup_words: &[u32],
    boundary_source_offset: usize,
    boundary_words: &[u32],
    data_writes: &[(u32, u32)],
    register_writes: &[(usize, u32)],
) -> GbaMachine {
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        8,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(rom_bytes, 0x0000, source_setup_words);
            write_arm_rom_words(rom_bytes, boundary_source_offset, boundary_words);
        },
        skip_bios_load,
        data_writes,
        register_writes,
        no_register_file_setup,
    )
}

fn build_thumb_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    source_setup_opcodes: &[u16],
    boundary_opcodes: &[u16],
    rom_word_writes: &[(usize, u32)],
    data_writes: &[(u32, u32)],
    register_writes: &[(usize, u32)],
) -> GbaMachine {
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        4,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, 0x0000, source_setup_opcodes);
            for (byte_offset, word) in rom_word_writes {
                rom_bytes[*byte_offset..*byte_offset + 4].copy_from_slice(&word.to_le_bytes());
            }
            write_halfwords(rom_bytes, 0x01FF_FFFC, boundary_opcodes);
        },
        skip_bios_load,
        data_writes,
        register_writes,
        configure_thumb_execution_mode,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        0x0000,
        &[0x2303, 0x2404, 0x2505, 0x2606],
        &[0xC000, 0x2202],
        &[],
        0,
        0,
        &[],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0000,
        &[0x2303, 0x2404, 0x2505, 0x2606],
        &[0xC000, 0x2202],
        &[],
        0,
        0,
        &[],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0020,
        &[0x2105],
        &[0xC800],
        &[0x0A00_0021],
        0,
        0,
        &[],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0020,
        &[0x2105],
        &[0xC800],
        &[0x0C00_0021],
        0,
        0,
        &[],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_pop_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        scenario,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        scenario,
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

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_thumb_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        0x0000,
        &[0x2202, 0x2303, 0x2404, 0x2505],
        &[
            u16::from(0xC000u16 | u16::from(thumb_block_transfer_register_mask(register_count))),
            0x2101,
        ],
        &[],
        0,
        1,
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0000,
        &[0x2202, 0x2303, 0x2404, 0x2505],
        &[
            u16::from(0xC000u16 | u16::from(thumb_block_transfer_register_mask(register_count))),
            0x2101,
        ],
        &[],
        0,
        1,
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
    )
}

fn build_thumb_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
    waitcnt: u16,
    source_setup_offset: usize,
    source_setup_opcodes: &[u16],
    block_transfer_opcodes: &[u16],
    loaded_words: &[u32],
    data_register_index: usize,
    register_words_start_index: usize,
    register_words: &[u32],
) -> GbaMachine {
    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        source_setup_offset,
        source_setup_opcodes,
        block_transfer_opcodes,
        loaded_words,
        data_register_index,
        register_words_start_index,
        register_words,
    )
}

fn build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    source_setup_offset: usize,
    source_setup_opcodes: &[u16],
    block_transfer_opcodes: &[u16],
    loaded_words: &[u32],
    data_register_index: usize,
    register_words_start_index: usize,
    register_words: &[u32],
) -> GbaMachine {
    let data_address = 0x0300_0100;
    let mut data_writes = Vec::with_capacity(loaded_words.len());
    for (word_index, word) in loaded_words.iter().enumerate() {
        data_writes.push((data_address + ((word_index as u32) * 4), *word));
    }

    let mut register_writes = Vec::with_capacity(register_words.len() + 1);
    register_writes.push((data_register_index, data_address));
    for (register_offset, register_word) in register_words.iter().enumerate() {
        register_writes.push((register_words_start_index + register_offset, *register_word));
    }

    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        4,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, source_setup_offset, source_setup_opcodes);
            write_halfwords(rom_bytes, 0x01FF_FFFC, block_transfer_opcodes);
        },
        skip_bios_load,
        &data_writes,
        &register_writes,
        configure_thumb_execution_mode,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        &[0xE3A0_2002, 0xE3A0_3003, 0xE3A0_4004],
        0xE8A0_0000,
        &[0xE3A0_1001],
        None,
        &[],
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_empty_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_2002, 0xE3A0_3003, 0xE3A0_4004],
        0xE8A0_0000,
        &[0xE3A0_1001],
        None,
        &[],
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_empty_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        &[],
        0xE8B0_0000,
        &[],
        Some(GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003)),
        &[0x0A00_0020],
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_empty_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[],
        0xE8B0_0000,
        &[],
        Some(GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003)),
        &[0x0C00_0020],
        &[],
    )
}

fn build_arm_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
    waitcnt: u16,
    source_setup_opcodes: &[u32],
    block_transfer_opcode: u32,
    fallthrough_opcodes: &[u32],
    target_opcode: Option<GamePakPrefetchTargetOpcode>,
    loaded_words: &[u32],
    register_words: &[u32],
) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        source_setup_opcodes,
        block_transfer_opcode,
        fallthrough_opcodes,
        target_opcode,
        loaded_words,
        register_words,
    )
}

fn build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
    waitcnt: u16,
    instruction_address: u32,
    source_setup_opcodes: &[u32],
    block_transfer_opcode: u32,
    fallthrough_opcodes: &[u32],
    target_opcode: Option<GamePakPrefetchTargetOpcode>,
    loaded_words: &[u32],
    register_words: &[u32],
) -> GbaMachine {
    let data_address = 0x0300_0100;
    let mut data_writes = Vec::with_capacity(loaded_words.len());
    for (word_index, word) in loaded_words.iter().enumerate() {
        data_writes.push((data_address + ((word_index as u32) * 4), *word));
    }

    let mut register_writes = Vec::with_capacity(register_words.len() + 1);
    register_writes.push((0, data_address));
    for (register_offset, register_word) in register_words.iter().enumerate() {
        register_writes.push((register_offset + 1, *register_word));
    }

    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        instruction_address,
        8,
        GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(rom_bytes, 0x0000, source_setup_opcodes);
            if let Some(target_opcode) = target_opcode {
                write_game_pak_prefetch_target_opcode(rom_bytes, target_opcode);
            }
            rom_bytes[0x01FF_FFF8..0x01FF_FFFC].copy_from_slice(&block_transfer_opcode.to_le_bytes());
            write_arm_rom_words(rom_bytes, 0x01FF_FFFC, fallthrough_opcodes);
        },
        skip_bios_load,
        &data_writes,
        &register_writes,
        no_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_program_counter_load_prefetch_test_machine(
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

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_program_counter_load_prefetch_test_machine(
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

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_mode_three_program_counter_load_prefetch_test_machine(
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

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_mode_three_program_counter_load_prefetch_test_machine(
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

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_arm_game_pak_rom_boundary_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        scenario,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_control_transfer_prefetch_test_machine(
    waitcnt: u16,
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
) -> GbaMachine {
    build_arm_game_pak_rom_boundary_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        scenario,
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

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_status_restoring_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE1B0_F002,
        &[(2, 0x0A00_0021)],
        Some(GamePakPrefetchTargetOpcode::Thumb(0x2505)),
        None,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_status_restoring_immediate_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE3B0_F001,
        &[],
        None,
        Some(0x2505),
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_status_restoring_register_move_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE1B0_F002,
        &[(2, 0x0C00_0021)],
        Some(GamePakPrefetchTargetOpcode::Thumb(0x2505)),
        None,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_status_restoring_immediate_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_status_restoring_data_processing_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE3B0_F001,
        &[],
        None,
        Some(0x2505),
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_block_transfer_program_counter_prefetch_test_machine(
        waitcnt,
        0xE8B0_8002,
        [0xAAAA_0001, 0x0A00_0020],
        GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003),
        false,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8B0_8002,
        [0xAAAA_0001, 0x0C00_0020],
        GamePakPrefetchTargetOpcode::Arm(0xE3A0_3003),
        false,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_block_transfer_program_counter_prefetch_test_machine(
        waitcnt,
        0xE8D0_8002,
        [0xBBBB_0002, 0x0A00_0021],
        GamePakPrefetchTargetOpcode::Thumb(0x2207),
        true,
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_special_load_multiple_program_counter_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        0xE8D0_8002,
        [0xBBBB_0002, 0x0C00_0021],
        GamePakPrefetchTargetOpcode::Thumb(0x2207),
        true,
    )
}

fn build_arm_game_pak_rom0_to_rom1_block_transfer_program_counter_prefetch_test_machine(
    waitcnt: u16,
    instruction_opcode: u32,
    loaded_words: [u32; 2],
    target_opcode: GamePakPrefetchTargetOpcode,
    restore_thumb_state: bool,
) -> GbaMachine {
    build_arm_game_pak_rom_boundary_block_transfer_program_counter_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        instruction_opcode,
        loaded_words,
        target_opcode,
        restore_thumb_state,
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

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(8));

    build_arm_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        &[0xE3A0_2002, 0xE3A0_3003, 0xE3A0_4004, 0xE3A0_5005],
        0xE8A0_0000u32 | u32::from(arm_block_transfer_register_mask(register_count)),
        &[0xE3A0_1001],
        None,
        &[],
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_store_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(8));

    build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_2002, 0xE3A0_3003, 0xE3A0_4004, 0xE3A0_5005],
        0xE8A0_0000u32 | u32::from(arm_block_transfer_register_mask(register_count)),
        &[0xE3A0_1001],
        None,
        &[],
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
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

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_arm_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        &[0xE3A0_9009, 0xE3A0_A00A, 0xE3A0_B00B, 0xE3A0_C00C],
        0xE8B0_0000u32 | u32::from(arm_block_transfer_register_mask(register_count.min(7))),
        &[0xE3A0_8008],
        None,
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_arm_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_9009, 0xE3A0_A00A, 0xE3A0_B00B, 0xE3A0_C00C],
        0xE8B0_0000u32 | u32::from(arm_block_transfer_register_mask(register_count.min(7))),
        &[0xE3A0_8008],
        None,
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        8,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(rom_bytes, 0x0000, &[0xE001_0392, 0xE3A0_2002, 0xE3A0_3003]);
        },
        skip_bios_load,
        &[],
        &[(2, 2), (3, 0x1234_5678)],
        no_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_FINAL_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_4004, 0xE3A0_5005],
        0x01FF_FFFC,
        &[0xE001_0392],
        &[],
        &[(2, 2), (3, 0x1234_5678)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_4004, 0xE3A0_5005],
        0x01FF_FFFC,
        &[0xE001_0392],
        &[],
        &[(2, 2), (3, 0x1234_5678)],
    )
}

pub(in super::super) fn build_arm_game_pak_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        8,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(rom_bytes, 0x0000, &[0xE59F_1000, 0xE3A0_2002, 0x1234_5678]);
        },
        skip_bios_load,
        &[],
        &[],
        no_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_FINAL_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_2002, 0xE3A0_3003, 0x1234_5678],
        0x01FF_FFFC,
        &[0xE59F_1004],
        &[],
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_2002, 0xE3A0_3003, 0x1234_5678],
        0x01FF_FFFC,
        &[0xE59F_1004],
        &[],
        &[],
    )
}

pub(in super::super) fn build_arm_game_pak_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        8,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(rom_bytes, 0x0000, &[0xE1A0_1210, 0xE3A0_1001]);
        },
        skip_bios_load,
        &[],
        &[(0, 3), (2, 1)],
        no_register_file_setup,
    )
}

pub(in super::super) fn build_arm_game_pak_rom0_to_rom1_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_FINAL_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_3003],
        0x01FF_FFFC,
        &[0xE1A0_1210],
        &[],
        &[(0, 3), (2, 1)],
    )
}

pub(in super::super) fn build_arm_game_pak_rom1_to_rom2_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    build_arm_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        &[0xE3A0_3003],
        0x01FF_FFFC,
        &[0xE1A0_1210],
        &[],
        &[(0, 3), (2, 1)],
    )
}

pub(in super::super) fn build_arm_game_pak_iwram_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        8,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_arm_rom_words(rom_bytes, 0x0000, &[0xE8B0_0006, 0xE3A0_3003, 0xE3A0_4004]);
        },
        skip_bios_load,
        &[(data_address, 0x1111_2222), (data_address + 4, 0x3333_4444)],
        &[(0, data_address)],
        no_register_file_setup,
    )
}

pub(in super::super) fn build_thumb_game_pak_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        4,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, 0x0000, &[0x4901, 0x2202]);
            write_arm_rom_words(rom_bytes, 0x0008, &[0xCAFE_BABE]);
        },
        skip_bios_load,
        &[],
        &[],
        configure_thumb_execution_mode,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        &[0x2202, 0x2303, 0x2404, 0x2505],
        &[0x4902],
        &[(0x0008, 0xCAFE_BABE)],
        &[],
        &[],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
    build_thumb_game_pak_rom0_to_rom1_non_control_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        &[0x2202, 0x2303, 0x2404, 0x2505],
        &[0x4902],
        &[(0x0008, 0xCAFE_BABE)],
        &[],
        &[],
    )
}

pub(in super::super) fn build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let data_address = 0x0300_0100;
    build_game_pak_prefetch_test_machine_with_rom_setup(
        waitcnt,
        GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
        4,
        GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT,
        |rom_bytes| {
            write_halfwords(rom_bytes, 0x0000, &[0xC806, 0x2303, 0x2404]);
        },
        skip_bios_load,
        &[(data_address, 0x1111_2222), (data_address + 4, 0x3333_4444)],
        &[(0, data_address)],
        configure_thumb_execution_mode,
    )
}

pub(in super::super) fn build_thumb_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_thumb_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine(
        waitcnt,
        0x0000,
        &[0x46C0, 0x46C0, 0x46C0, 0x46C0],
        &[
            u16::from(0xC800u16 | u16::from(thumb_block_transfer_register_mask(register_count))),
            0x46C0,
        ],
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
        0,
        0,
        &[],
    )
}

pub(in super::super) fn build_thumb_game_pak_rom1_to_rom2_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
    let register_count = 7;
    let clamped_register_count = usize::from(register_count.min(7));

    build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine(
        waitcnt,
        GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0x0000,
        &[0x46C0, 0x46C0, 0x46C0, 0x46C0],
        &[
            u16::from(0xC800u16 | u16::from(thumb_block_transfer_register_mask(register_count))),
            0x46C0,
        ],
        &BLOCK_TRANSFER_TEST_WORDS[..clamped_register_count],
        0,
        0,
        &[],
    )
}
