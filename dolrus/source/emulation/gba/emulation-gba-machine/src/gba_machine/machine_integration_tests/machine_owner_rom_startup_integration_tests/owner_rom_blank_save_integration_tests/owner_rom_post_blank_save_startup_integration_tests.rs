use super::*;

#[test]
fn owner_rom_post_blank_save_startup_first_allocator_call_receives_the_shifted_size_and_returns_the_allocated_block_to_the_immediate_post_call_continuation() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_allocator_stub_state(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    initialize_owner_rom_startup_entry(&mut machine);

    let allocator_call_entry_previous_address =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_ALLOCATOR_STUB_ADDRESS, 65_536);

    assert_eq!(
        allocator_call_entry_previous_address,
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_BRANCH_ADDRESS)
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_ALLOCATOR_STUB_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_BYTE_COUNT
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0001);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_DESCRIPTOR_LITERAL_ADDRESS
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_LINK_REGISTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );

    let allocator_return_previous_address =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_ADDRESS, 32);

    assert_eq!(allocator_return_previous_address, Some(OWNER_ROM_ALLOCATOR_STUB_RETURN_BRANCH_ADDRESS));
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_LINK_REGISTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER + OWNER_ROM_ALLOCATOR_POINTER_STRIDE
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_blank_save_startup_immediately_stashes_the_first_allocated_block_pointer_and_zero_fills_it_through_the_next_cpu_set_handoff() {
    let _test_lock = owner_rom_blank_save_test_lock();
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
    write_word(
        &mut machine,
        OWNER_ROM_POST_BLANK_SAVE_RUNTIME_TABLE_PRIMARY_ALLOCATION_POINTER_SLOT_ADDRESS,
        0xDEAD_BEEF,
    );
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_SOURCE_ADDRESS, 0xA5A5_5A5A);
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, 0x1122_3344);
    write_word(&mut machine, allocated_block_end_address - 4, 0x5566_7788);
    write_word(&mut machine, allocated_block_end_address, 0x99AA_BBCC);
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_allocator_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_ADDRESS, 65_536);

    assert!(reached_allocator_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATOR_CALL_RETURN_ADDRESS)
    );

    let zero_fill_call_entry_previous_address =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 32);

    assert_eq!(
        zero_fill_call_entry_previous_address,
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_CALL_BRANCH_ADDRESS)
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_SOURCE_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_CONTROL
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_LINK_REGISTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_RUNTIME_TABLE_PRIMARY_ALLOCATION_POINTER_SLOT_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_SOURCE_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER), 0x0000_0000);
    assert_eq!(read_word(&machine, allocated_block_end_address - 4), 0x0000_0000);

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_HELPER_RETURN_STUB_ADDRESS)
    );
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER), 0x0000_0000);
    assert_eq!(read_word(&machine, allocated_block_end_address - 4), 0x0000_0000);

    let recent_hle_software_interrupt_state = machine.recent_hle_software_interrupt_state().unwrap();
    let expected_zero_fill_summary = format!(
        "CpuSet(src=0x{OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_SOURCE_ADDRESS:08X},dst=0x{OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER:08X},ctrl=0x{OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_CONTROL:08X})"
    );
    assert!(
        recent_hle_software_interrupt_state
            .entries()
            .iter()
            .any(|entry| {
                entry.execution_mode() == ArmExecutionMode::Thumb
                    && entry.instruction_address() == OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS
                    && entry.software_interrupt_summary() == expected_zero_fill_summary
            })
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_CONTINUATION_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_LINK_REGISTER
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_RUNTIME_TABLE_PRIMARY_ALLOCATION_POINTER_SLOT_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_blank_save_startup_seeds_the_runtime_transfer_table_fill_loop_and_advances_cleanly_to_the_second_chunk() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let first_chunk_end_address = OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_CHUNK_BYTE_COUNT;
    let first_chunk_last_pair_first_word_address = first_chunk_end_address - 8;
    let first_chunk_last_pair_second_word_address = first_chunk_end_address - 4;

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_allocator_stub_state(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER);
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_zero_fill_return_continuation =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_CONTINUATION_ADDRESS, 65_536);

    assert!(reached_zero_fill_return_continuation);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_ZERO_FILL_RETURN_CONTINUATION_ADDRESS)
    );
    write_word(&mut machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4, 0xA5A5_5A5A);
    write_word(&mut machine, first_chunk_last_pair_first_word_address, 0x5566_7788);
    write_word(&mut machine, first_chunk_last_pair_second_word_address, 0x99AA_BBCC);
    write_word(&mut machine, first_chunk_end_address, 0xCAFEBABE);

    let reached_table_fill_loop_entry =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_ENTRY_ADDRESS, 16);

    assert!(reached_table_fill_loop_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(6).unwrap(),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(7).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_COUNTER_INITIAL_VALUE
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS), 0xDEAD_BEEF);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4), 0xA5A5_5A5A);
    assert_eq!(read_word(&machine, first_chunk_end_address), 0xCAFEBABE);

    let reached_first_chunk_complete =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_CHUNK_COMPLETE_ADDRESS, 64);

    assert!(reached_first_chunk_complete);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_CHUNK_COMPLETE_ADDRESS)
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD
    );
    assert_eq!(
        read_word(&machine, first_chunk_last_pair_first_word_address),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_FIRST_WORD
    );
    assert_eq!(
        read_word(&machine, first_chunk_last_pair_second_word_address),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_SECOND_WORD
    );
    assert_eq!(read_word(&machine, first_chunk_end_address), 0xCAFEBABE);

    let second_chunk_loop_entry_previous_address =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_ENTRY_ADDRESS, 8);

    assert_eq!(
        second_chunk_loop_entry_previous_address,
        Some(OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_BACK_BRANCH_ADDRESS)
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(6).unwrap(),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_CHUNK_BYTE_COUNT
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(7).unwrap(),
        OWNER_ROM_POST_BLANK_SAVE_TABLE_FILL_LOOP_COUNTER_AFTER_FIRST_CHUNK
    );
    assert_eq!(read_word(&machine, first_chunk_end_address), 0xCAFEBABE);
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_blank_save_startup_allocates_zero_fills_and_initializes_runtime_tables_before_follow_on_calls() {
    let _test_lock = owner_rom_blank_save_test_lock();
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
