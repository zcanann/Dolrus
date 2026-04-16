use super::super::owner_rom_startup_loop_test_support::{
    build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers, stage_owner_rom_startup_entry_callback_return_surface,
};
use super::*;

#[test]
fn owner_rom_startup_entry_reaches_the_first_shared_loop_iteration_return_with_real_shared_helpers() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    let reached_startup_loop_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_startup_loop_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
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
        read_word(&machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS), 0x0000_0200);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4), 0x0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6), 0x0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS), 0x0000_0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS), 0x0000);
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_entry_reaches_the_first_iteration_return_with_the_no_bios_irq_handler_pointer_populated_but_iwram_handler_window_still_uninitialized() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    let reached_startup_loop_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_startup_loop_iteration_return);
    assert_eq!(
        read_word(&machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
    );

    let irq_handler_window_words = (0..8usize)
        .map(|window_word_index| read_word(&machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + (window_word_index as u32 * 4)))
        .collect::<Vec<_>>();

    assert_eq!(
        irq_handler_window_words,
        vec![
            0xFFFF_FFFF,
            0xFFFF_FFFF,
            0xFFFF_FFFF,
            0xFFFF_FFFF,
            0xFFFF_FFFF,
            0xFFFF_FFFF,
            0xFFFF_FFFF,
            0xFFFF_FFFF,
        ]
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_entry_first_shared_loop_iteration_return_surface_is_unchanged_when_real_shared_loop_prepare_producer_bytes_are_present() {
    let mut baseline_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut producer_enabled_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_producer_and_callback_helpers();

    let baseline_reached_iteration_return =
        step_machine_until_current_instruction_address(&mut baseline_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);
    let producer_enabled_reached_iteration_return =
        step_machine_until_current_instruction_address(&mut producer_enabled_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(baseline_reached_iteration_return);
    assert!(producer_enabled_reached_iteration_return);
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
fn owner_rom_startup_entry_reenters_and_reaches_the_second_shared_loop_iteration_return_with_real_shared_helpers_while_the_runtime_loop_counter_remains_zero() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    let reached_first_startup_loop_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_startup_loop_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    let reached_second_startup_loop_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_second_startup_loop_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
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
        read_word(&machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS), 0x0000_0200);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4), 0x0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6), 0x0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS), 0x0000_0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS), 0x0000);
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_entry_first_iteration_return_still_retains_the_loop_front_reentry_volatile_register_mismatch_set_after_the_real_callback_return_boundary_is_seeded_with_the_startup_entry_resume_surface()
 {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_second_iteration_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    let full_startup_entry_reached_iteration_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);
    let staged_second_iteration_reached_callback_return = step_machine_until_current_instruction_address(
        &mut staged_second_iteration_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_iteration_return);
    assert!(staged_second_iteration_reached_callback_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );

    stage_owner_rom_startup_entry_callback_return_surface(&mut staged_second_iteration_machine);

    let staged_second_iteration_reached_iteration_return =
        step_machine_until_current_instruction_address(&mut staged_second_iteration_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 262_144);

    assert!(staged_second_iteration_reached_iteration_return);
    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&staged_second_iteration_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0001);

    for register_index in [
        1usize,
        4usize,
        5usize,
        6usize,
        7usize,
        ARM_STACK_POINTER_REGISTER_INDEX,
    ] {
        assert_eq!(
            full_startup_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            staged_second_iteration_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            "register r{register_index} diverged after callback-return surface staging"
        );
    }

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
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(3)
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
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_8061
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
            .read_register(4)
            .unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS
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
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS | 1
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        read_word(
            &staged_second_iteration_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS
        )
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        read_word(
            &staged_second_iteration_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS
        )
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        read_word(&staged_second_iteration_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS)
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        read_word(
            &staged_second_iteration_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS
        )
    );
    assert_eq!(
        read_word(
            &full_startup_entry_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS
        ),
        read_word(
            &staged_second_iteration_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS
        )
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        read_word(
            &staged_second_iteration_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS
        )
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS),
        read_halfword(
            &staged_second_iteration_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS
        )
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn owner_rom_startup_entry_callback_return_boundary_stack_surface_matches_the_staged_second_iteration_after_resume_staging() {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_second_iteration_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    let full_startup_entry_reached_callback_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let staged_second_iteration_reached_callback_return = step_machine_until_current_instruction_address(
        &mut staged_second_iteration_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_callback_return);
    assert!(staged_second_iteration_reached_callback_return);

    stage_owner_rom_startup_entry_callback_return_surface(&mut staged_second_iteration_machine);

    for register_index in [
        0usize,
        1,
        2,
        3,
        4,
        5,
        6,
        7,
        8,
        12,
        ARM_STACK_POINTER_REGISTER_INDEX,
        ARM_LINK_REGISTER_INDEX,
    ] {
        assert_eq!(
            full_startup_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            staged_second_iteration_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap()
        );
    }

    let full_stack_pointer = full_startup_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let staged_stack_pointer = staged_second_iteration_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    for stack_slot_offset in [
        -0x20i32, -0x1C, -0x18, -0x14, -0x10, -0x0C, -0x08, -0x04, 0x00, 0x04, 0x08, 0x0C, 0x10, 0x14,
    ] {
        let stack_address = full_stack_pointer.wrapping_add_signed(stack_slot_offset);
        assert_eq!(
            read_word(&full_startup_entry_machine, stack_address),
            read_word(&staged_second_iteration_machine, staged_stack_pointer.wrapping_add_signed(stack_slot_offset)),
            "stack slot {stack_slot_offset:+#06X} diverged at the callback-return boundary"
        );
    }

    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&staged_second_iteration_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
}

#[test]
fn owner_rom_startup_entry_callback_return_boundary_status_surface_matches_the_staged_second_iteration_after_resume_staging() {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_second_iteration_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    let full_startup_entry_reached_callback_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let staged_second_iteration_reached_callback_return = step_machine_until_current_instruction_address(
        &mut staged_second_iteration_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_callback_return);
    assert!(staged_second_iteration_reached_callback_return);

    stage_owner_rom_startup_entry_callback_return_surface(&mut staged_second_iteration_machine);

    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits(),
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits()
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|saved_program_status_register| saved_program_status_register.bits()),
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|saved_program_status_register| saved_program_status_register.bits())
    );
}
