use super::super::*;

#[test]
fn owner_rom_startup_entry_shared_prepare_reentry_has_not_yet_converged_on_a_clean_second_iteration_prepare_surface() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS: u32 = 0x0801_9A6C;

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

    staged_second_iteration_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    let full_startup_entry_reached_shared_prepare_body =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS, 262_144);
    let staged_second_iteration_reached_shared_prepare_body =
        step_machine_until_current_instruction_address(&mut staged_second_iteration_machine, OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_shared_prepare_body);
    assert!(staged_second_iteration_reached_shared_prepare_body);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS)
    );
    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS)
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
            .read_register(0)
            .unwrap(),
        0x0000_0096
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0801_7E29
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0300_07CC
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0300_07CC
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FC8
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FE8
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E21
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E21
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn owner_rom_startup_entry_shared_prepare_reentry_already_differs_from_a_clean_second_iteration_at_shared_loop_reentry() {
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
            .read_register(0)
            .unwrap(),
        0x0000_0096
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0801_7E29
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0300_07CC
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0300_07CC
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn owner_rom_startup_entry_shared_prepare_reentry_already_differs_from_a_clean_second_iteration_at_prepare_helper_entry() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS: u32 = OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS;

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

    staged_second_iteration_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    let full_startup_entry_reached_shared_prepare_entry =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS, 262_144);
    let staged_second_iteration_reached_shared_prepare_entry =
        step_machine_until_current_instruction_address(&mut staged_second_iteration_machine, OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_shared_prepare_entry);
    assert!(staged_second_iteration_reached_shared_prepare_entry);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS)
    );
    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS)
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
            .read_register(0)
            .unwrap(),
        0x0000_0096
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0801_7E29
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0300_07CC
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0300_07CC
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E21
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E21
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn owner_rom_startup_entry_shared_prepare_entry_preserved_registers_already_differ_before_prepare_prologue_pushes_begin() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS: u32 = OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS;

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

    staged_second_iteration_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    let full_startup_entry_reached_shared_prepare_entry =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS, 262_144);
    let staged_second_iteration_reached_shared_prepare_entry =
        step_machine_until_current_instruction_address(&mut staged_second_iteration_machine, OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_shared_prepare_entry);
    assert!(staged_second_iteration_reached_shared_prepare_entry);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS)
    );
    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS)
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&staged_second_iteration_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0001);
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
        0x0801_7E21
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E21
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
