use super::*;

#[test]
fn owner_rom_post_soft_reset_startup_allocates_the_shallow_startup_stack_frame_in_the_prologue_before_any_blank_save_or_runtime_setup_logic_runs() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_PROLOGUE_FUNCTION_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_STACK_POINTER
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_PROLOGUE_STACK_FRAME_PUSH_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_STACK_POINTER - 0x14
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();
    machine.execute_next_arm7tdmi_instruction().unwrap();
    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_PROLOGUE_CALLEE_SAVE_PUSH_ADDRESS)
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_STACK_POINTER - 0x1C
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_PROLOGUE_STACK_FRAME_COMPLETE_ADDRESS)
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
fn owner_rom_post_soft_reset_startup_has_already_dropped_to_the_shallower_stack_by_blank_save_return_and_keeps_it_into_the_immediate_continuation() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_startup_prologue_continuation_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_STACK_POINTER
    );

    let reached_blank_save_init_return = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_RETURN_ADDRESS, 65_536);

    assert!(reached_blank_save_init_return);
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

    let reached_prologue_continuation_entry =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_POST_BLANK_SAVE_RETURN_CONTINUATION_ENTRY_ADDRESS, 8);

    assert!(reached_prologue_continuation_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_POST_BLANK_SAVE_RETURN_CONTINUATION_ENTRY_ADDRESS)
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
fn owner_rom_post_soft_reset_startup_has_already_dropped_to_the_shallower_stack_by_blank_save_entry_before_blank_save_executes() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_STACK_POINTER
    );

    let reached_blank_save_entry = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert!(reached_blank_save_entry);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS)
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
fn owner_rom_post_soft_reset_startup_has_already_dropped_to_the_shallower_stack_by_the_immediate_pre_branch_call_site_before_blank_save_entry() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let reached_pre_blank_save_call_site = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS, 65_536);

    assert!(reached_pre_blank_save_call_site);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS)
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
        Some(OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS)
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
fn owner_rom_post_soft_reset_startup_first_reaches_the_shallow_stack_surface_immediately_after_the_callee_save_push_in_the_startup_prologue() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let shallow_stack_transition =
        step_machine_until_stack_pointer_with_previous_and_current_instruction_addresses(&mut machine, OWNER_ROM_SHALLOW_STARTUP_STACK_POINTER, 65_536);

    assert_eq!(
        shallow_stack_transition,
        Some((
            Some(OWNER_ROM_STARTUP_PROLOGUE_CALLEE_SAVE_PUSH_ADDRESS),
            Some(OWNER_ROM_STARTUP_PROLOGUE_STACK_FRAME_COMPLETE_ADDRESS),
        ))
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_PROLOGUE_STACK_FRAME_COMPLETE_ADDRESS)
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
fn owner_rom_post_soft_reset_startup_reaches_blank_save_entry_from_a_single_immediate_pre_branch_call_site() {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let previous_instruction_address =
        step_machine_until_current_instruction_address_with_previous_address(&mut machine, OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS, 65_536);

    assert_eq!(previous_instruction_address, Some(OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS));
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS)
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_post_soft_reset_startup_preserves_the_pre_blank_save_working_register_surface_into_blank_save_entry_while_setting_the_observed_thumb_branch_link_surface()
 {
    let _test_lock = owner_rom_blank_save_test_lock();
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_prologue_function_bytes(&mut rom_bytes);
    copy_owner_rom_blank_save_init_function_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_startup_entry(&mut machine);

    let reached_pre_blank_save_call_site = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS, 65_536);

    assert!(reached_pre_blank_save_call_site);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS)
    );

    let pre_blank_save_working_registers: [u32; 13] = std::array::from_fn(|general_register_index| {
        machine
            .arm7tdmi_register_file()
            .read_register(general_register_index)
            .unwrap()
    });
    let pre_blank_save_stack_pointer = machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    machine.execute_next_arm7tdmi_instruction().unwrap();

    let blank_save_entry_working_registers: [u32; 13] = std::array::from_fn(|general_register_index| {
        machine
            .arm7tdmi_register_file()
            .read_register(general_register_index)
            .unwrap()
    });

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_BLANK_SAVE_INIT_FUNCTION_ADDRESS)
    );
    assert_eq!(blank_save_entry_working_registers, pre_blank_save_working_registers);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        pre_blank_save_stack_pointer
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_PRE_BLANK_SAVE_CALL_SITE_ADDRESS + 3
    );
    assert_no_pending_dma(&machine);
}
