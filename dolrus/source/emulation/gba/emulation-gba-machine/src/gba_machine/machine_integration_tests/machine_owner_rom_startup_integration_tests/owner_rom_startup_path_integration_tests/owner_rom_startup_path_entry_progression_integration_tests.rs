use super::*;

#[test]
fn owner_rom_startup_entry_callback_return_surface_is_unchanged_when_real_shared_loop_prepare_producer_bytes_are_present() {
    let mut baseline_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut producer_enabled_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_producer_and_callback_helpers();

    let baseline_reached_callback_return =
        step_machine_until_current_instruction_address(&mut baseline_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let producer_enabled_reached_callback_return =
        step_machine_until_current_instruction_address(&mut producer_enabled_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);

    assert!(baseline_reached_callback_return);
    assert!(producer_enabled_reached_callback_return);
    assert_eq!(
        baseline_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(
        producer_enabled_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(read_word(&baseline_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &producer_enabled_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS
        ),
        0x0000_0000
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0000_0096
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0000_0096
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E25
    );
    assert_eq!(
        producer_enabled_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E25
    );
    assert_no_pending_dma(&baseline_machine);
    assert_no_pending_dma(&producer_enabled_machine);
}

#[test]
fn owner_rom_follow_on_startup_configures_runtime_tables_and_allocates_follow_on_state_before_hardware_setup() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_follow_on_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_follow_on_startup_state(&mut machine);

    let reached_follow_on_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_follow_on_setup_block_end);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0080
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS), 0x03FF);
    for descriptor_address in [
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0030,
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0044,
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_0058,
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 0x0000_006C,
    ] {
        assert_eq!(machine.memory_map.read_u8(descriptor_address).unwrap(), 0x0A);
        assert_eq!(machine.memory_map.read_u8(descriptor_address + 1).unwrap(), 0x02);
    }
    assert_eq!(
        read_word(&machine, OWNER_ROM_FIRST_FOLLOW_ON_POINTER_SLOT_ADDRESS),
        OWNER_ROM_FIRST_FOLLOW_ON_ALLOCATION_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_SECOND_FOLLOW_ON_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SECOND_FOLLOW_ON_ALLOCATION_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_THIRD_FOLLOW_ON_POINTER_SLOT_ADDRESS),
        OWNER_ROM_THIRD_FOLLOW_ON_ALLOCATION_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_hardware_setup_primes_runtime_flags_and_io_before_mode_branch_selection() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_startup_hardware_setup_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_owner_rom_follow_on_return_stubs(&mut rom_bytes);
    write_owner_rom_hardware_setup_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_hardware_setup_startup_state(&mut machine);

    let reached_hardware_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_hardware_setup_block_end);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IME_OFFSET), 0x0001);
    assert_eq!(read_io_halfword(&machine, GBA_IO_REGISTER_IE_OFFSET) & 0x0001, 0x0001);
    assert_eq!(read_halfword(&machine, OWNER_ROM_STARTUP_CONTROL_HALFWORD_ADDRESS), 0x0008);
    assert_eq!(read_halfword(&machine, OWNER_ROM_STARTUP_BACKDROP_HALFWORD_ADDRESS), 0x7FFF);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_HARDWARE_STATUS_WORD_ADDRESS), 0xFFFF_FFFF);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS), 0xFFFF);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS + 2), 0xFFFF);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap()
            & 0x08,
        0x08
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_non_mode_two_startup_branch_allocates_primary_state_and_reaches_shared_startup_loop() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_startup_follow_on_bytes(&mut rom_bytes);
    copy_owner_rom_startup_hardware_setup_bytes(&mut rom_bytes);
    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_allocator_return_stub_to_rom(&mut rom_bytes);
    write_allocator_return_stub_to_rom_address(&mut rom_bytes, OWNER_ROM_SECOND_ALLOCATOR_STUB_ADDRESS);
    write_owner_rom_follow_on_return_stubs(&mut rom_bytes);
    write_owner_rom_hardware_setup_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_branch_return_stubs(&mut rom_bytes);
    write_owner_rom_mode_query_stub_to_rom(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_hardware_setup_startup_state(&mut machine);

    let reached_shared_startup_loop_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_entry);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS),
        OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0001);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(3).unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_entry_has_already_dropped_to_the_shallower_stack_by_post_blank_save_completion_and_retains_it_through_follow_on_setup_completion() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );

    let reached_post_blank_save_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_post_blank_save_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_STARTUP_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );

    let reached_follow_on_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_follow_on_setup_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_entry_has_already_dropped_to_the_shallower_stack_by_follow_on_setup_completion_and_retains_it_through_first_shared_loop_entry() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );

    let reached_follow_on_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_follow_on_setup_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_FOLLOW_ON_SETUP_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );

    let reached_hardware_setup_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_hardware_setup_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_HARDWARE_SETUP_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );

    let reached_shared_startup_loop_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(reached_shared_startup_loop_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_entry_already_differs_from_the_staged_shared_loop_entry_stack_surface_before_the_first_iteration_runs() {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let staged_shared_loop_entry_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, false);

    let full_startup_entry_reached_shared_loop_entry =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_shared_loop_entry);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS),
        OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER
    );
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_ALLOCATOR_NEXT_POINTER_ADDRESS),
        OWNER_ROM_POST_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
    );
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0001
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0001
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_TEMPLATE_ADDRESS
    );
    let full_startup_entry_stack_pointer = full_startup_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let staged_shared_loop_entry_stack_pointer = staged_shared_loop_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    assert_eq!(full_startup_entry_stack_pointer, 0x0300_7FDC);
    assert_eq!(staged_shared_loop_entry_stack_pointer, 0x0300_7FFC);
    assert_ne!(full_startup_entry_stack_pointer, staged_shared_loop_entry_stack_pointer);
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &staged_shared_loop_entry_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS
        ),
        0x0000_0000
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &staged_shared_loop_entry_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS
        ),
        0x0000_0000
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &staged_shared_loop_entry_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS
        ),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &full_startup_entry_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS
        ),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &staged_shared_loop_entry_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS
        ),
        0x0000_0000
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &staged_shared_loop_entry_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS
        ),
        0x0000_0000
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS),
        0x0000
    );
    assert_eq!(
        read_halfword(
            &staged_shared_loop_entry_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS
        ),
        0x0000
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_shared_loop_entry_machine);
}

#[test]
fn owner_rom_startup_entry_shared_loop_entry_preserved_register_value_sources_already_differ_before_the_first_iteration_runs() {
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let staged_shared_loop_entry_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, false);

    let full_startup_entry_reached_shared_loop_entry =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_shared_loop_entry);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(7)
            .unwrap(),
        0x0000_0004
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(7)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );

    let full_preserved_register_value_sources =
        full_startup_entry_machine.format_arm7tdmi_register_value_sources_report("shared loop entry preserved register value sources", &[4, 5, 6, 7]);
    let staged_preserved_register_value_sources =
        staged_shared_loop_entry_machine.format_arm7tdmi_register_value_sources_report("shared loop entry preserved register value sources", &[4, 5, 6, 7]);

    assert!(full_preserved_register_value_sources.contains("shared loop entry preserved register value sources:"));
    assert!(full_preserved_register_value_sources.contains("r4=0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("Thumb 0x08017E04: 0x4C09 r4 0x0203FFF8 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08017E04: load32 0x08017E2C -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("r5=0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("Thumb 0x08017CCA: 0x4D21 r5 0x0000007F -> 0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08017CCA: load32 0x08017D50 -> 0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("r6=0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("Thumb 0x08017BA2: 0x1C26 r6 0x03000BCC -> 0x0300034C"));
    assert!(full_preserved_register_value_sources.contains(
        "source register source: Thumb 0x08017B58: 0x4C7B r4 0x0300004C -> 0x0300034C"
    ));
    assert!(full_preserved_register_value_sources.contains("r7=0x00000004"));
    assert!(full_preserved_register_value_sources.contains("Thumb 0x08017BA0: 0x2704 r7 0x00000002 -> 0x00000004"));

    assert!(staged_preserved_register_value_sources.contains("shared loop entry preserved register value sources:"));
    assert!(staged_preserved_register_value_sources.contains("r4=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r5=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r6=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r7=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("  r4=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r5=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r6=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r7=0x00000000\n    none"));
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_shared_loop_entry_machine);
}

#[test]
fn owner_rom_startup_entry_has_already_dropped_to_the_shallower_stack_by_blank_save_return_and_retains_it_in_the_immediate_post_return_continuation() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );

    let reached_blank_save_return = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS, 262_144);

    assert!(reached_blank_save_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0000_0080);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0046);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x0500_FCDE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0801_8B75);
    assert_eq!(machine.arm7tdmi_register_file().read_register(12).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_8C27
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS + 2)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0000_0800);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0046);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), 0x0500_FCDE);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 0x0801_8B75);
    assert_eq!(machine.arm7tdmi_register_file().read_register(12).unwrap(), 0x0000_0000);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_8C27
    );
    assert_no_pending_dma(&machine);
}
