use super::super::*;
use crate::gba_machine::machine_integration_tests::machine_owner_rom_startup_integration_tests::owner_rom_startup_addresses::OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS;

#[test]
fn owner_rom_startup_entry_callback_return_bl_sequence_still_differs_from_a_clean_second_iteration_before_loop_front_entry() {
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_BRANCH_SECOND_HALFWORD_ADDRESS: u32 = 0x0801_7E26;
    const OWNER_ROM_STARTUP_LOOP_FRONT_ENTRY_ADDRESS: u32 = 0x0801_7E34;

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

    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    staged_second_iteration_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_BRANCH_SECOND_HALFWORD_ADDRESS)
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
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E28
    );

    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_ENTRY_ADDRESS)
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0000_0096
    );
    assert_eq!(
        full_startup_entry_machine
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
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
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
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E29
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn owner_rom_startup_entry_shared_loop_reentry_preserved_register_value_sources_still_point_back_to_the_shared_prepare_restore_pop() {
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

    let full_preserved_register_value_sources =
        full_startup_entry_machine.format_arm7tdmi_register_value_sources_report("shared loop reentry preserved register value sources", &[4, 5, 6, 7]);
    let staged_preserved_register_value_sources =
        staged_second_iteration_machine.format_arm7tdmi_register_value_sources_report("shared loop reentry preserved register value sources", &[4, 5, 6, 7]);

    assert!(full_preserved_register_value_sources.contains("shared loop reentry preserved register value sources:"));
    assert!(full_preserved_register_value_sources.contains("r4=0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("Thumb 0x08019B94:"));
    assert!(full_preserved_register_value_sources.contains("r4 0x00000000 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FC8 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("r5=0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("r5 0x00000000 -> 0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FCC -> 0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("r6=0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("r6 0x00000000 -> 0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FD0 -> 0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("r7=0x00000004"));
    assert!(full_preserved_register_value_sources.contains("r7 0x00000000 -> 0x00000004"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FD4 -> 0x00000004"));

    assert!(staged_preserved_register_value_sources.contains("shared loop reentry preserved register value sources:"));
    assert!(staged_preserved_register_value_sources.contains("r4=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("Thumb 0x08018060: 0xBCF0 r4 0x00000200 -> 0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("source load: Thumb 0x08018060: load32 0x03007FE8 -> 0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("source write: Thumb 0x08017E34: store16 0x03007FE8 <- 0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("source register source: none"));
    assert!(staged_preserved_register_value_sources.contains("r6=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("source load: Thumb 0x08018060: load32 0x03007FF0 -> 0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r7=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("source load: Thumb 0x08018060: load32 0x03007FF4 -> 0x00000000"));
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn owner_rom_startup_entry_callback_return_already_differs_from_a_clean_second_iteration_at_the_iteration_return_boundary() {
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
    assert_ne!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0000_0096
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
    assert_ne!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_ne!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0000
    );
    assert_ne!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0000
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
    assert_ne!(staged_second_iteration_stack_pointer, full_startup_entry_stack_pointer);
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E25
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn owner_rom_startup_entry_callback_return_preserved_registers_already_differ_before_iteration_return_branches_back_into_shared_loop() {
    const OWNER_ROM_STAGED_SECOND_ITERATION_CALLBACK_RETURN_LINK_REGISTER_VALUE: u32 = 0x0801_8061;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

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
        OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET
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
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS | 1
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STAGED_SECOND_ITERATION_CALLBACK_RETURN_LINK_REGISTER_VALUE
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn owner_rom_startup_entry_callback_return_handoff_from_the_shared_callback_arm_target_already_restores_the_divergent_preserved_surface() {
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_RETURN_ADDRESS: u32 = 0x0800_07B8;
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_END_ADDRESS: u32 = 0x0800_081C;
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_RETURN_OPCODE: u32 = 0xE12F_FF1E;
    const OWNER_ROM_STAGED_SECOND_ITERATION_CALLBACK_RETURN_LINK_REGISTER_VALUE: u32 = 0x0801_8061;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_second_iteration_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    let mut full_startup_entry_previous_instruction_address = None;
    let mut full_startup_entry_reached_callback_return = false;
    for _instruction_index in 0..524_288 {
        let current_instruction_address = full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address();
        if current_instruction_address == Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS) {
            full_startup_entry_reached_callback_return = true;
            break;
        }

        full_startup_entry_previous_instruction_address = current_instruction_address;
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    let mut staged_second_iteration_reached_first_iteration_return = false;
    for _instruction_index in 0..262_144 {
        let current_instruction_address = staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address();
        if current_instruction_address == Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS) {
            staged_second_iteration_reached_first_iteration_return = true;
            break;
        }

        staged_second_iteration_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    assert!(full_startup_entry_reached_callback_return);
    assert!(staged_second_iteration_reached_first_iteration_return);
    assert_eq!(
        full_startup_entry_previous_instruction_address,
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_RETURN_ADDRESS)
    );
    assert!(
        (OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS..OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_END_ADDRESS)
            .contains(&full_startup_entry_previous_instruction_address.unwrap())
    );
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

    let full_startup_entry_recent_control_transfer_report = full_startup_entry_machine.format_arm7tdmi_recent_control_transfer_report();
    let full_startup_entry_callback_return_source_address = full_startup_entry_previous_instruction_address.unwrap();
    assert!(full_startup_entry_recent_control_transfer_report.contains("recent control transfers:"));
    assert!(
        full_startup_entry_recent_control_transfer_report.contains(&format!(
            "Arm 0x{full_startup_entry_callback_return_source_address:08X}: 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_RETURN_OPCODE:08X} -> Thumb 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS:08X}"
        ))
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
        OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET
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
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS | 1
    );
    assert_eq!(
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STAGED_SECOND_ITERATION_CALLBACK_RETURN_LINK_REGISTER_VALUE
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn owner_rom_startup_entry_callback_return_handoff_preserved_register_value_sources_still_point_back_to_the_shared_prepare_restore_pop() {
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_RETURN_ADDRESS: u32 = 0x0800_07B8;
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_END_ADDRESS: u32 = 0x0800_081C;
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_RETURN_OPCODE: u32 = 0xE12F_FF1E;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_second_iteration_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    let mut full_startup_entry_previous_instruction_address = None;
    let mut full_startup_entry_reached_callback_return = false;
    for _instruction_index in 0..524_288 {
        let current_instruction_address = full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address();
        if current_instruction_address == Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS) {
            full_startup_entry_reached_callback_return = true;
            break;
        }

        full_startup_entry_previous_instruction_address = current_instruction_address;
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    let mut staged_second_iteration_reached_first_iteration_return = false;
    for _instruction_index in 0..262_144 {
        let current_instruction_address = staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address();
        if current_instruction_address == Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS) {
            staged_second_iteration_reached_first_iteration_return = true;
            break;
        }

        staged_second_iteration_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    assert!(full_startup_entry_reached_callback_return);
    assert!(staged_second_iteration_reached_first_iteration_return);
    assert_eq!(
        full_startup_entry_previous_instruction_address,
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_RETURN_ADDRESS)
    );
    assert!(
        (OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS..OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_END_ADDRESS)
            .contains(&full_startup_entry_previous_instruction_address.unwrap())
    );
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

    let full_startup_entry_recent_control_transfer_report = full_startup_entry_machine.format_arm7tdmi_recent_control_transfer_report();
    let full_startup_entry_callback_return_source_address = full_startup_entry_previous_instruction_address.unwrap();
    assert!(full_startup_entry_recent_control_transfer_report.contains("recent control transfers:"));
    assert!(
        full_startup_entry_recent_control_transfer_report.contains(&format!(
            "Arm 0x{full_startup_entry_callback_return_source_address:08X}: 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_RETURN_OPCODE:08X} -> Thumb 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS:08X}"
        ))
    );

    let full_preserved_register_value_sources =
        full_startup_entry_machine.format_arm7tdmi_register_value_sources_report("callback return preserved register value sources", &[4, 5, 6, 7]);
    let staged_preserved_register_value_sources =
        staged_second_iteration_machine.format_arm7tdmi_register_value_sources_report("callback return preserved register value sources", &[4, 5, 6, 7]);

    assert!(full_preserved_register_value_sources.contains("callback return preserved register value sources:"));
    assert!(full_preserved_register_value_sources.contains("r4=0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("Thumb 0x08019B94: 0xBCF0 r4 0x00000000 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FC8 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("source write: Thumb 0x08019A64: store16 0x03007FC8 <- 0x0000D7C0"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017E04: 0x4C09 r4 0x0203FFF8 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("r5=0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FCC -> 0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("r6=0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FD0 -> 0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("r7=0x00000004"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FD4 -> 0x00000004"));

    assert!(staged_preserved_register_value_sources.contains("callback return preserved register value sources:"));
    assert!(staged_preserved_register_value_sources.contains("r4=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("Thumb 0x08018060: 0xBCF0 r4 0x00000200 -> 0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("source load: Thumb 0x08018060: load32 0x03007FE8 -> 0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("source write: Thumb 0x08017E34: store16 0x03007FE8 <- 0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("source register source: none"));
    assert!(staged_preserved_register_value_sources.contains("r6=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("source load: Thumb 0x08018060: load32 0x03007FF0 -> 0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r7=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("source load: Thumb 0x08018060: load32 0x03007FF4 -> 0x00000000"));
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}
