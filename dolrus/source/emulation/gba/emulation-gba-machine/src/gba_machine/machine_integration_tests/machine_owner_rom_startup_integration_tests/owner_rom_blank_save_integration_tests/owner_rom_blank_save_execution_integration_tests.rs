use super::*;

#[test]
fn owner_rom_post_soft_reset_startup_blank_save_prologue_immediately_saves_the_incoming_thumb_link_surface_before_the_first_internal_cpu_set_call() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS)
    );

    let blank_save_entry_link_register = machine
        .arm7tdmi_register_file()
        .read_register(ARM_LINK_REGISTER_INDEX)
        .unwrap();
    let blank_save_entry_stack_pointer = machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_PROLOGUE_PUSH_COMPLETE_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        blank_save_entry_link_register
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        blank_save_entry_link_register
    );
    assert_eq!(blank_save_entry_stack_pointer, OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER);

    let first_internal_cpu_set_call_surface = step_machine_until_register_value_with_previous_and_current_instruction_addresses(
        &mut machine,
        ARM_LINK_REGISTER_INDEX,
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_ADDRESS,
        256,
    );

    assert_eq!(
        first_internal_cpu_set_call_surface,
        Some((
            Some(OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_CALL_BRANCH_COMPLETE_ADDRESS),
            Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS),
        ))
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_ADDRESS
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_first_blank_save_cpu_set_zero_fills_the_first_region_and_returns_to_blank_save_while_preserving_the_saved_caller_surface()
{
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
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);
    machine.execute_next_arm7tdmi_instruction().unwrap();

    let saved_caller_link_surface = read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C);
    let reached_first_cpu_set_helper = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS, 256);

    assert!(reached_first_cpu_set_helper);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_SOURCE_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_CONTROL
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_RETURN_STUB_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );
    assert_eq!(read_word(&machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address), 0x99AA_BBCC);

    let recent_hle_software_interrupt_state = machine.recent_hle_software_interrupt_state().unwrap();
    let expected_first_cpu_set_summary = format!(
        "CpuSet(src=0x{OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_SOURCE_ADDRESS:08X},dst=0x{OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS:08X},ctrl=0x{OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_CONTROL:08X})"
    );
    assert!(
        recent_hle_software_interrupt_state
            .entries()
            .iter()
            .any(|entry| {
                entry.execution_mode() == ArmExecutionMode::Thumb
                    && entry.instruction_address() == OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS
                    && entry.software_interrupt_summary() == expected_first_cpu_set_summary
            })
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_CONTINUATION_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_ADDRESS
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_second_blank_save_cpu_set_zero_fills_the_second_region_and_returns_to_blank_save_while_preserving_the_saved_caller_surface()
 {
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
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);
    machine.execute_next_arm7tdmi_instruction().unwrap();

    let saved_caller_link_surface = read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C);

    let reached_first_cpu_set_return_continuation =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_CONTINUATION_ADDRESS, 256);

    assert!(reached_first_cpu_set_return_continuation);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_RETURN_CONTINUATION_ADDRESS)
    );
    assert_eq!(read_word(&machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address), 0x99AA_BBCC);

    let second_internal_cpu_set_call_surface = step_machine_until_register_value_with_previous_and_current_instruction_addresses(
        &mut machine,
        ARM_LINK_REGISTER_INDEX,
        OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_RETURN_ADDRESS,
        256,
    );

    assert_eq!(
        second_internal_cpu_set_call_surface,
        Some((
            Some(OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_CALL_BRANCH_COMPLETE_ADDRESS),
            Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS),
        ))
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(1).unwrap(),
        OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(2).unwrap(),
        OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_CONTROL
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(read_word(&machine, OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_ADDRESS), 0);
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_ADDRESS + 4),
        OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_SECOND_WORD
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_RETURN_STUB_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );
    assert_eq!(read_word(&machine, OWNER_ROM_FIRST_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, first_zero_fill_end_address), 0x99AA_BBCC);
    assert_eq!(read_word(&machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address - 4), 0);
    assert_eq!(read_word(&machine, second_zero_fill_end_address), 0x1357_9BDF);

    let recent_hle_software_interrupt_state = machine.recent_hle_software_interrupt_state().unwrap();
    let expected_second_cpu_set_summary = format!(
        "CpuSet(src=0x{OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_SOURCE_ADDRESS:08X},dst=0x{OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS:08X},ctrl=0x{OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_CONTROL:08X})"
    );
    assert!(
        recent_hle_software_interrupt_state
            .entries()
            .iter()
            .any(|entry| {
                entry.execution_mode() == ArmExecutionMode::Thumb
                    && entry.instruction_address() == OWNER_ROM_CPU_SET_HLE_STUB_ADDRESS
                    && entry.software_interrupt_summary() == expected_second_cpu_set_summary
            })
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_RETURN_CONTINUATION_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_SECOND_CPU_SET_RETURN_ADDRESS
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_blank_save_brands_the_post_blank_save_allocation_header_immediately_after_the_second_cpu_set_returns() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();
    let second_zero_fill_end_address = OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + (OWNER_ROM_SECOND_ZERO_FILL_WORD_COUNT * 4);

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    write_word(&mut machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS, 0xDEAD_BEEF);
    write_word(&mut machine, OWNER_ROM_SECOND_ZERO_FILL_DESTINATION_ADDRESS + 4, 0xA5A5_5A5A);
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_SIZE_WORD_ADDRESS, 0x1122_3344);
    write_word(&mut machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER, 0x5566_7788);
    write_word(&mut machine, second_zero_fill_end_address - 4, 0xCAFEBABE);
    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);
    machine.execute_next_arm7tdmi_instruction().unwrap();

    let saved_caller_link_surface = read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C);
    let completed_allocation_header_write_block = step_machine_until_current_instruction_address_with_previous_address(
        &mut machine,
        OWNER_ROM_BLANK_SAVE_POST_SECOND_CPU_SET_ALLOCATION_HEADER_WRITE_COMPLETE_ADDRESS,
        512,
    );

    assert_eq!(
        completed_allocation_header_write_block,
        Some(OWNER_ROM_BLANK_SAVE_POST_SECOND_CPU_SET_ALLOCATION_HEADER_FINAL_TAG_BYTE_WRITE_ADDRESS)
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_POST_SECOND_CPU_SET_ALLOCATION_HEADER_WRITE_COMPLETE_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_BLANK_SAVE_FIRST_CPU_SET_HELPER_STACK_POINTER
    );
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_ADDRESS + 4), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_SIZE_WORD_ADDRESS),
        OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_SIZE_WORD
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_TAG_ADDRESS)
            .unwrap(),
        b'F'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_TAG_ADDRESS + 1)
            .unwrap(),
        b'R'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_TAG_ADDRESS + 2)
            .unwrap(),
        b'E'
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_HEADER_TAG_ADDRESS + 3)
            .unwrap(),
        b'E'
    );
    assert_eq!(read_word(&machine, OWNER_ROM_POST_BLANK_SAVE_ALLOCATION_POINTER), 0x0000_0000);
    assert_eq!(read_word(&machine, second_zero_fill_end_address - 4), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_BLANK_SAVE_ENTRY_PUSHED_STACK_POINTER + 0x0C),
        saved_caller_link_surface
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_blank_save_epilogue_restores_the_prologue_saved_thumb_link_surface_into_r0_before_branching_back_to_the_startup_return_site()
 {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);

    let blank_save_entry_link_register = machine
        .arm7tdmi_register_file()
        .read_register(ARM_LINK_REGISTER_INDEX)
        .unwrap();

    machine.execute_next_arm7tdmi_instruction().unwrap();

    let restored_return_register_surface =
        step_machine_until_register_value_with_previous_and_current_instruction_addresses(&mut machine, 0, blank_save_entry_link_register, 65_536);

    assert_eq!(
        restored_return_register_surface,
        Some((
            Some(OWNER_ROM_BLANK_SAVE_EPILOGUE_RETURN_REGISTER_RESTORE_ADDRESS),
            Some(OWNER_ROM_BLANK_SAVE_EPILOGUE_RETURN_BRANCH_ADDRESS),
        ))
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_EPILOGUE_RETURN_BRANCH_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), blank_save_entry_link_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_RESTORED_THUMB_RETURN_TARGET_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_blank_save_return_target_immediately_replaces_the_restored_r0_return_surface_with_the_follow_on_allocation_size_constant()
{
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);

    let blank_save_entry_link_register = machine
        .arm7tdmi_register_file()
        .read_register(ARM_LINK_REGISTER_INDEX)
        .unwrap();

    machine.execute_next_arm7tdmi_instruction().unwrap();

    let reached_restored_thumb_return_target =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_RESTORED_THUMB_RETURN_TARGET_ADDRESS, 65_536);

    assert!(reached_restored_thumb_return_target);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_RESTORED_THUMB_RETURN_TARGET_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), blank_save_entry_link_register);

    let preserved_register_1 = machine.arm7tdmi_register_file().read_register(1).unwrap();
    let preserved_register_2 = machine.arm7tdmi_register_file().read_register(2).unwrap();
    let preserved_register_3 = machine.arm7tdmi_register_file().read_register(3).unwrap();
    let preserved_stack_pointer = machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let preserved_link_register = machine
        .arm7tdmi_register_file()
        .read_register(ARM_LINK_REGISTER_INDEX)
        .unwrap();

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), 0x0000_0080);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), preserved_register_1);
    assert_eq!(machine.arm7tdmi_register_file().read_register(2).unwrap(), preserved_register_2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), preserved_register_3);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        preserved_stack_pointer
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        preserved_link_register
    );
    assert_no_pending_dma(&machine);
}
