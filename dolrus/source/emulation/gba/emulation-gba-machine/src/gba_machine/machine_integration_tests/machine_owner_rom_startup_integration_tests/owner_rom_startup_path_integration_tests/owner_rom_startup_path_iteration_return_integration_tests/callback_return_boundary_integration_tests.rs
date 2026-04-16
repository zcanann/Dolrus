use super::*;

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
