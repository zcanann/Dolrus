use super::super::super::owner_rom_startup_loop_test_support::{
    build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers, stage_owner_rom_startup_entry_callback_return_surface,
    stage_owner_rom_startup_entry_real_second_iteration_loop_front_reentry_surface, stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface,
};
use super::super::*;
use emulation_arm_core::ArmProgramStatusRegister;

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
fn owner_rom_startup_entry_shared_loop_reentry_matches_the_staged_second_iteration_through_the_callback_return_suffix_before_diverging_at_the_loop_front_stack_handoff()
 {
    const OWNER_ROM_CALLBACK_RETURN_SUFFIX_STEP_ADDRESSES: [u32; 3] = [0x0801_7E24, 0x0801_7E26, 0x0801_7E34];
    const OWNER_ROM_STARTUP_ENTRY_REENTRY_FALLTHROUGH_ADDRESS: u32 = 0x0801_7E28;
    const OWNER_ROM_STAGED_SECOND_ITERATION_REENTRY_BRANCH_TARGET_ADDRESS: u32 = 0x0801_7E36;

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

    for expected_instruction_address in OWNER_ROM_CALLBACK_RETURN_SUFFIX_STEP_ADDRESSES {
        assert_eq!(
            full_startup_entry_machine
                .runtime_state()
                .unwrap()
                .current_instruction_address(),
            Some(expected_instruction_address)
        );
        assert_eq!(
            staged_second_iteration_machine
                .runtime_state()
                .unwrap()
                .current_instruction_address(),
            Some(expected_instruction_address)
        );
        for register_index in 0..16usize {
            assert_eq!(
                full_startup_entry_machine
                    .arm7tdmi_register_file()
                    .read_register(register_index)
                    .unwrap(),
                staged_second_iteration_machine
                    .arm7tdmi_register_file()
                    .read_register(register_index)
                    .unwrap(),
                "register r{register_index} diverged before the loop-front stack handoff"
            );
        }
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        staged_second_iteration_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_ENTRY_REENTRY_FALLTHROUGH_ADDRESS)
    );
    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STAGED_SECOND_ITERATION_REENTRY_BRANCH_TARGET_ADDRESS)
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
        0x0300_7FC8
    );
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
        9,
        10,
        11,
        12,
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
                .unwrap(),
            "register r{register_index} diverged before the loop-front control-flow split"
        );
    }
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&staged_second_iteration_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn owner_rom_startup_entry_loop_front_reentry_fallthrough_surface_matches_a_staged_second_iteration_after_reentry_staging() {
    const OWNER_ROM_STARTUP_ENTRY_REENTRY_FALLTHROUGH_ADDRESS: u32 = 0x0801_7E28;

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

    for _suffix_instruction_index in 0..3 {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }
    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut staged_second_iteration_machine);

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_ENTRY_REENTRY_FALLTHROUGH_ADDRESS)
    );
    assert_eq!(
        staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_ENTRY_REENTRY_FALLTHROUGH_ADDRESS)
    );

    for register_index in 0..16usize {
        assert_eq!(
            full_startup_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            staged_second_iteration_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            "register r{register_index} diverged at the loop-front reentry fallthrough"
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
        let full_stack_slot_address = full_stack_pointer.wrapping_add_signed(stack_slot_offset);
        let staged_stack_slot_address = staged_stack_pointer.wrapping_add_signed(stack_slot_offset);
        assert_eq!(
            read_word(&full_startup_entry_machine, full_stack_slot_address),
            read_word(&staged_second_iteration_machine, staged_stack_slot_address),
            "stack slot {stack_slot_offset:+#06X} diverged at the loop-front reentry fallthrough"
        );
    }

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
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        read_word(&staged_second_iteration_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS)
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn loaded_program_entry_second_iteration_reentry_fallthrough_isolates_the_remaining_stack_base_divergence_from_the_staged_second_iteration_surface() {
    let loaded_program_entry_machine =
        super::super::owner_rom_startup_path_real_entry_machine_builder::build_loaded_program_entry_owner_rom_machine_at_second_iteration_reentry_fallthrough(
            true,
        );
    let mut staged_second_iteration_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut staged_second_iteration_machine);

    assert_eq!(
        loaded_program_entry_machine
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
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    for register_index in [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12] {
        assert_eq!(
            loaded_program_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            staged_second_iteration_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            "register r{register_index} diverged at the real second-iteration reentry fallthrough"
        );
    }

    let loaded_program_entry_cpsr_bits = loaded_program_entry_machine
        .arm7tdmi_register_file()
        .program_status_register()
        .bits();
    let staged_second_iteration_cpsr_bits = staged_second_iteration_machine
        .arm7tdmi_register_file()
        .program_status_register()
        .bits();

    assert_eq!(loaded_program_entry_cpsr_bits, 0x6000_003F);
    assert_eq!(staged_second_iteration_cpsr_bits, 0x0000_003F);
    assert_eq!(
        loaded_program_entry_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|saved_program_status_register: ArmProgramStatusRegister| saved_program_status_register.bits()),
        staged_second_iteration_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|saved_program_status_register: ArmProgramStatusRegister| saved_program_status_register.bits()),
        "SPSR diverged at the real second-iteration reentry fallthrough"
    );

    let loaded_program_entry_link_register = loaded_program_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_LINK_REGISTER_INDEX)
        .unwrap();
    let staged_second_iteration_link_register = staged_second_iteration_machine
        .arm7tdmi_register_file()
        .read_register(ARM_LINK_REGISTER_INDEX)
        .unwrap();

    assert_eq!(loaded_program_entry_link_register, 0x0801_7E29);
    assert_eq!(staged_second_iteration_link_register, 0x0801_7E21);
    assert_eq!(
        loaded_program_entry_link_register.wrapping_sub(staged_second_iteration_link_register),
        0x0000_0008,
        "the real second-iteration reentry fallthrough still carries the exact callback-return link register from skip-BIOS boot"
    );

    let loaded_program_entry_stack_pointer = loaded_program_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let staged_second_iteration_stack_pointer = staged_second_iteration_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    assert_eq!(loaded_program_entry_stack_pointer, 0x0300_7EE0);
    assert_eq!(staged_second_iteration_stack_pointer, 0x0300_7FDC);
    assert_eq!(
        staged_second_iteration_stack_pointer.wrapping_sub(loaded_program_entry_stack_pointer),
        0x0000_00FC,
        "the remaining second-iteration reentry divergence should only be the startup stack base offset"
    );

    for stack_slot_offset in [
        -0x20i32, -0x1C, -0x18, -0x14, -0x10, -0x0C, -0x08, -0x04, 0x00, 0x04, 0x08, 0x0C, 0x10, 0x14,
    ] {
        let loaded_program_entry_stack_slot_address = loaded_program_entry_stack_pointer.wrapping_add_signed(stack_slot_offset);
        let staged_second_iteration_stack_slot_address = staged_second_iteration_stack_pointer.wrapping_add_signed(stack_slot_offset);
        assert_eq!(
            read_word(&loaded_program_entry_machine, loaded_program_entry_stack_slot_address),
            read_word(&staged_second_iteration_machine, staged_second_iteration_stack_slot_address),
            "stack slot {stack_slot_offset:+#06X} diverged relative to the current stack pointer at the real second-iteration reentry fallthrough"
        );
    }

    assert_no_pending_dma(&loaded_program_entry_machine);
    assert_no_pending_dma(&staged_second_iteration_machine);
}

#[test]
fn loaded_program_entry_second_iteration_reentry_fallthrough_matches_a_restaged_real_second_iteration_surface() {
    let loaded_program_entry_machine =
        super::super::owner_rom_startup_path_real_entry_machine_builder::build_loaded_program_entry_owner_rom_machine_at_second_iteration_reentry_fallthrough(
            true,
        );
    let mut restaged_real_second_iteration_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    stage_owner_rom_startup_entry_real_second_iteration_loop_front_reentry_surface(&mut restaged_real_second_iteration_machine);

    assert_eq!(
        loaded_program_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(
        restaged_real_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    for register_index in 0..16usize {
        assert_eq!(
            loaded_program_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            restaged_real_second_iteration_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            "register r{register_index} diverged from the real second-iteration reentry fallthrough surface"
        );
    }

    assert_eq!(
        loaded_program_entry_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits(),
        0x6000_003F
    );
    assert_eq!(
        loaded_program_entry_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits(),
        restaged_real_second_iteration_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .bits(),
        "CPSR diverged from the real second-iteration reentry fallthrough surface"
    );
    assert_eq!(
        loaded_program_entry_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|saved_program_status_register: ArmProgramStatusRegister| saved_program_status_register.bits()),
        restaged_real_second_iteration_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .ok()
            .map(|saved_program_status_register: ArmProgramStatusRegister| saved_program_status_register.bits()),
        "SPSR diverged from the real second-iteration reentry fallthrough surface"
    );

    let loaded_program_entry_stack_pointer = loaded_program_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let restaged_real_second_iteration_stack_pointer = restaged_real_second_iteration_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    assert_eq!(loaded_program_entry_stack_pointer, 0x0300_7EE0);
    assert_eq!(loaded_program_entry_stack_pointer, restaged_real_second_iteration_stack_pointer);

    for stack_slot_offset in [
        -0x20i32, -0x1C, -0x18, -0x14, -0x10, -0x0C, -0x08, -0x04, 0x00, 0x04, 0x08, 0x0C, 0x10, 0x14,
    ] {
        let loaded_program_entry_stack_slot_address = loaded_program_entry_stack_pointer.wrapping_add_signed(stack_slot_offset);
        let restaged_real_second_iteration_stack_slot_address = restaged_real_second_iteration_stack_pointer.wrapping_add_signed(stack_slot_offset);
        assert_eq!(
            read_word(&loaded_program_entry_machine, loaded_program_entry_stack_slot_address),
            read_word(&restaged_real_second_iteration_machine, restaged_real_second_iteration_stack_slot_address),
            "stack slot {stack_slot_offset:+#06X} diverged from the real second-iteration reentry fallthrough surface"
        );
    }

    assert_eq!(
        read_word(&loaded_program_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        read_word(&restaged_real_second_iteration_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS)
    );
    assert_no_pending_dma(&loaded_program_entry_machine);
    assert_no_pending_dma(&restaged_real_second_iteration_machine);
}
