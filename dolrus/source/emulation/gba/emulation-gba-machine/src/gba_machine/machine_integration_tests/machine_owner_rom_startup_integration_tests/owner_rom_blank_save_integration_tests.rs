use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::{GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::super::super::GbaMachine;
use super::super::machine_test_support::{assert_no_pending_dma, read_io_halfword, read_word, write_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS,
    OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT, OWNER_ROM_FREE_METADATA_ADDRESS, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT,
    OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS, OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD,
    OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD, OWNER_ROM_RETURN_SENTINEL_ADDRESS, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS,
    OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT, OWNER_ROM_STACK_POINTER,
};
use super::owner_rom_startup_machine_state_support::{
    initialize_allocator_stub_state, initialize_owner_rom_blank_save_entry, initialize_owner_rom_startup_entry, step_machine_until_current_instruction_address,
};
use super::owner_rom_startup_rom_support::{
    build_owner_rom_test_cartridge, copy_owner_rom_blank_save_init_function_bytes, copy_owner_rom_startup_prologue_continuation_bytes,
    copy_owner_rom_startup_prologue_function_bytes, write_allocator_return_stub_to_rom, write_owner_rom_common_blank_save_scaffolding,
    write_owner_rom_common_startup_scaffolding,
};

#[test]
fn owner_rom_blank_save_initialization_brands_free_metadata_and_clears_the_expected_regions() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let first_zero_fill_end_address = OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT * 4);
    let second_zero_fill_end_address = OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT * 4);

    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_blank_save_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS, 0x1122_3344);
    write_word(&mut machine, first_zero_fill_end_address - 4, 0x5566_7788);
    write_word(&mut machine, first_zero_fill_end_address, 0x99AA_BBCC);
    write_word(&mut machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, second_zero_fill_end_address - 4, 0xA5A5_5A5A);
    write_word(&mut machine, second_zero_fill_end_address, 0x1357_9BDF);
    initialize_owner_rom_blank_save_entry(&mut machine);

    let reached_return_sentinel = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 16_384);

    assert!(reached_return_sentinel);
    assert_eq!(machine.arm7tdmi_register_file().read_register(13).unwrap(), OWNER_ROM_STACK_POINTER);
    assert_eq!(read_word(&machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address), 0x99AA_BBCC);
    assert_eq!(read_word(&machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address), 0x1357_9BDF);
    assert_eq!(read_word(&machine, OWNER_ROM_FREE_METADATA_ADDRESS - 4), 0x0000_5C29);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS)
            .unwrap(),
        b'F'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 1)
            .unwrap(),
        b'R'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 2)
            .unwrap(),
        b'E'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 3)
            .unwrap(),
        b'E'
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_reaches_blank_save_init_and_returns_with_expected_mmio_and_memory_state() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let first_zero_fill_end_address = OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_FIRST_ZERO_FILL_WORD_COUNT * 4);
    let second_zero_fill_end_address = OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT * 4);

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS, 0x1122_3344);
    write_word(&mut machine, first_zero_fill_end_address - 4, 0x5566_7788);
    write_word(&mut machine, first_zero_fill_end_address, 0x99AA_BBCC);
    write_word(&mut machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, second_zero_fill_end_address - 4, 0xA5A5_5A5A);
    write_word(&mut machine, second_zero_fill_end_address, 0x1357_9BDF);
    machine.memory_map.write_u8(0x0203_FFFF, 0x00).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x120E))
        .unwrap();
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_init_return = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS, 65_536);

    assert!(reached_blank_save_init_return);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0x0000);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x0000);
    assert_eq!(read_word(&machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address), 0x99AA_BBCC);
    assert_eq!(read_word(&machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address), 0x1357_9BDF);
    assert_eq!(read_word(&machine, OWNER_ROM_FREE_METADATA_ADDRESS - 4), 0x0000_5C29);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS)
            .unwrap(),
        b'F'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 1)
            .unwrap(),
        b'R'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 2)
            .unwrap(),
        b'E'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_FREE_METADATA_ADDRESS + 3)
            .unwrap(),
        b'E'
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_blank_save_startup_allocates_zero_fills_and_initializes_runtime_tables_before_follow_on_calls() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let allocated_block_end_address = OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT;

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_allocator_stub_state(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, 0x1122_3344);
    write_word(&mut machine, allocated_block_end_address - 4, 0x5566_7788);
    write_word(&mut machine, allocated_block_end_address, 0x99AA_BBCC);
    machine.memory_map.write_u8(0x0203_FFFF, 0x00).unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), 0x120E))
        .unwrap();
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_post_blank_save_startup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS, 131_072);

    assert!(reached_post_blank_save_startup_block_end);
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER), 0);
    assert_eq!(read_word(&machine, allocated_block_end_address - 4), 0);

    let final_runtime_table_write_pointer = machine.arm7tdmi_register_file().read_register(6).unwrap();
    let runtime_table_base_address = final_runtime_table_write_pointer - 0x0000_0880;
    let runtime_table_fill_region_start_address = runtime_table_base_address + 0x0000_0080;
    let runtime_table_fill_region_end_address = runtime_table_fill_region_start_address + 0x0000_0800;

    assert_eq!(
        read_word(&machine, runtime_table_base_address + 4),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );
    assert_eq!(
        read_word(&machine, runtime_table_fill_region_start_address),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD
    );
    assert_eq!(
        read_word(&machine, runtime_table_fill_region_start_address + 4),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD
    );
    assert_eq!(
        read_word(&machine, runtime_table_fill_region_end_address - 8),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD
    );
    assert_eq!(
        read_word(&machine, runtime_table_fill_region_end_address - 4),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD
    );

    let recent_hle_software_interrupt_state = machine.recent_hle_software_interrupt_state().unwrap();
    assert!(
        recent_hle_software_interrupt_state
            .entries()
            .iter()
            .any(|entry| {
                entry.execution_mode() == ArmExecutionMode::Thumb
                    && entry.instruction_address() == OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS
                    && entry.software_interrupt_summary() == "CpuSet(src=0x03007FDC,dst=0x02000C90,ctrl=0x05000200)"
            })
    );
    assert_no_pending_dma(&machine);
}
