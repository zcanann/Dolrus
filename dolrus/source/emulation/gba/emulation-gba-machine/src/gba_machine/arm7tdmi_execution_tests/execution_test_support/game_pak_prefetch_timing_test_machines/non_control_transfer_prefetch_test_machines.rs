use emulation_gba_io::GBA_IO_REGISTER_WAITCNT_OFFSET;

use super::super::super::super::GbaMachine;
use super::super::game_pak_test_machine_builder::{configure_thumb_execution_mode, no_register_file_setup, skip_bios_load};
use super::super::{
    GAME_PAK_PREFETCH_BOUNDARY_TEST_ROM_BYTE_COUNT, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_FINAL_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM0_TO_ROM1_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_ARM_SOURCE_INSTRUCTION_ADDRESS, GAME_PAK_PREFETCH_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_SOURCE_DATA_ADDRESS, GAME_PAK_PREFETCH_SOURCE_DATA_VALUE, GAME_PAK_PREFETCH_SOURCE_INSTRUCTION_ADDRESS,
    GAME_PAK_PREFETCH_TEST_ROM_BYTE_COUNT, write_halfwords,
};
use super::{
    BLOCK_TRANSFER_TEST_WORDS, build_game_pak_prefetch_test_machine_with_rom_setup, build_thumb_game_pak_rom_boundary_block_transfer_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_block_transfer_prefetch_test_machine, seed_arm_game_pak_prefetch_state, seed_thumb_game_pak_prefetch_state,
    thumb_block_transfer_register_mask, write_arm_rom_words,
};

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;

pub(crate) fn build_arm_game_pak_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_store_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_store_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_stale_prefetch_state_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_prefetch_capacity_saturation_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_seeded_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_seeded_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_rom0_to_rom1_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_rom0_to_rom1_seeded_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_rom1_to_rom2_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_rom1_to_rom2_seeded_prefetch_queue_extension_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_rom0_to_rom1_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_rom1_to_rom2_multiply_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_rom0_to_rom1_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_rom1_to_rom2_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_rom0_to_rom1_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_rom1_to_rom2_register_shift_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_arm_game_pak_iwram_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_literal_load_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom0_to_rom1_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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

pub(crate) fn build_thumb_game_pak_rom1_to_rom2_load_multiple_prefetch_test_machine(waitcnt: u16) -> GbaMachine {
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
