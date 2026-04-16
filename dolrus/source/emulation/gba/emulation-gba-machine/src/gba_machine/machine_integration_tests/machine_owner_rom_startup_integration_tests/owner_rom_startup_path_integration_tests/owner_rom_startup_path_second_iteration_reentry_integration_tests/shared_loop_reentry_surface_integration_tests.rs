use super::super::super::owner_rom_startup_loop_test_support::{
    build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers, stage_owner_rom_startup_entry_callback_return_surface,
};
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
fn owner_rom_startup_entry_and_the_staged_second_iteration_report_the_first_post_callback_return_reentry_divergence() {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_second_iteration_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);
    let mut aligned_history = Vec::new();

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

    for step_index in 0..64usize {
        let full_instruction_address = full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address();
        let staged_instruction_address = staged_second_iteration_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address();
        let full_stack_pointer = full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap();
        let staged_stack_pointer = staged_second_iteration_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap();
        let full_registers = (0..16usize)
            .map(|register_index| {
                full_startup_entry_machine
                    .arm7tdmi_register_file()
                    .read_register(register_index)
                    .unwrap()
            })
            .collect::<Vec<_>>();
        let staged_registers = (0..16usize)
            .map(|register_index| {
                staged_second_iteration_machine
                    .arm7tdmi_register_file()
                    .read_register(register_index)
                    .unwrap()
            })
            .collect::<Vec<_>>();

        if full_instruction_address != staged_instruction_address || full_registers != staged_registers {
            panic!(
                "aligned_history={aligned_history:?}\nfirst divergence at step {step_index}: full={full_instruction_address:?} staged={staged_instruction_address:?}\nfull_sp=0x{full_stack_pointer:08X} staged_sp=0x{staged_stack_pointer:08X}\nfull={full_registers:08X?}\nstaged={staged_registers:08X?}"
            );
        }

        aligned_history.push((step_index, full_instruction_address, full_stack_pointer));

        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        staged_second_iteration_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    panic!("no divergence observed within 64 instructions after callback return staging");
}
