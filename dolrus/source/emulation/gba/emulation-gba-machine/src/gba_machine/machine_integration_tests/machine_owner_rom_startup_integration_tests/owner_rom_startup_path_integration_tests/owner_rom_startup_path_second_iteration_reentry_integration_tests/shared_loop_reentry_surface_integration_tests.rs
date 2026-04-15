use super::super::*;

#[test]
fn owner_rom_startup_entry_second_iteration_shared_loop_reentry_surface_is_unchanged_when_real_shared_loop_prepare_producer_bytes_are_present() {
    let mut baseline_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut producer_enabled_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_producer_and_callback_helpers();

    let baseline_reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut baseline_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);
    let producer_enabled_reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut producer_enabled_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(baseline_reached_first_iteration_return);
    assert!(producer_enabled_reached_first_iteration_return);
    assert_eq!(
        baseline_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(
        producer_enabled_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    producer_enabled_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        baseline_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        producer_enabled_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        baseline_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS)
            .unwrap(),
        producer_enabled_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_MODE_FLAG_ADDRESS)
            .unwrap()
    );
    assert_eq!(
        baseline_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        producer_enabled_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap()
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        read_word(&producer_enabled_machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS)
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS)
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS),
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS)
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS)
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS),
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS)
    );
    assert_eq!(
        read_halfword(&baseline_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4),
        read_halfword(&producer_enabled_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4)
    );
    assert_eq!(
        read_halfword(&baseline_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6),
        read_halfword(&producer_enabled_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6)
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS)
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS)
    );
    assert_eq!(
        baseline_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        producer_enabled_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap()
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS)
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        read_word(
            &producer_enabled_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS
        )
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS)
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        read_word(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS)
    );
    assert_eq!(
        read_halfword(&baseline_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS),
        read_halfword(&producer_enabled_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS)
    );
    for register_index in [
        0usize,
        1usize,
        2usize,
        3usize,
        12usize,
        ARM_STACK_POINTER_REGISTER_INDEX,
        ARM_LINK_REGISTER_INDEX,
    ] {
        assert_eq!(
            baseline_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            producer_enabled_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap()
        );
    }
    assert_no_pending_dma(&baseline_machine);
    assert_no_pending_dma(&producer_enabled_machine);
}

#[test]
fn owner_rom_startup_entry_shared_loop_reentry_preserved_registers_already_differ_before_branching_into_shared_prepare() {
    const OWNER_ROM_STAGED_SECOND_ITERATION_SHARED_LOOP_REENTRY_LINK_REGISTER_VALUE: u32 = 0x0801_8061;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_second_iteration_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    let full_startup_entry_reached_callback_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let staged_second_iteration_reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut staged_second_iteration_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_callback_return);
    assert!(staged_second_iteration_reached_first_iteration_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    let full_startup_entry_reached_shared_loop_reentry =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 262_144);

    staged_second_iteration_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert!(full_startup_entry_reached_shared_loop_reentry);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&staged_second_iteration_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0001);
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&staged_second_iteration_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &staged_second_iteration_machine,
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
            &staged_second_iteration_machine,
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
            &staged_second_iteration_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS
        ),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        staged_second_iteration_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS),
        0x0000
    );
    assert_eq!(
        read_halfword(
            &staged_second_iteration_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS
        ),
        0x0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(7)
            .unwrap(),
        0x0000_0004
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(7)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS | 1
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STAGED_SECOND_ITERATION_SHARED_LOOP_REENTRY_LINK_REGISTER_VALUE
    );

    let full_startup_entry_stack_pointer = full_startup_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let staged_second_iteration_stack_pointer = staged_second_iteration_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    assert_eq!(full_startup_entry_stack_pointer, 0x0300_7FDC);
    assert_eq!(staged_second_iteration_stack_pointer, 0x0300_7FFC);
    assert_eq!(read_word(&full_startup_entry_machine, full_startup_entry_stack_pointer), 0x0000_0000);
    assert_eq!(read_word(&staged_second_iteration_machine, staged_second_iteration_stack_pointer), 0x0300_004C);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}
