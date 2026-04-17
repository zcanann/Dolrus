use super::*;

#[test]
fn owner_rom_blank_save_initialization_brands_free_metadata_and_clears_the_expected_regions() {
    let _test_lock = owner_rom_blank_save_test_lock();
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
    let _test_lock = owner_rom_blank_save_test_lock();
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
