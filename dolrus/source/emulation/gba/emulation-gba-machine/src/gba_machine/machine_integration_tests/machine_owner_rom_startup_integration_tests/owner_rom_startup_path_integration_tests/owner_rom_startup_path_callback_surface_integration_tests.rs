use super::*;
use crate::gba_machine::machine_integration_tests::machine_owner_rom_startup_integration_tests::owner_rom_startup_addresses::OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS;
use crate::gba_machine::machine_integration_tests::machine_owner_rom_startup_integration_tests::owner_rom_startup_loop_test_support::build_initialized_owner_rom_shared_loop_callback_machine;
use crate::gba_machine::machine_integration_tests::machine_owner_rom_startup_integration_tests::owner_rom_startup_rom_support::OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS;

#[test]
fn owner_rom_startup_entry_shared_prepare_register_restore_stack_words_already_differ_before_final_register_restore_pop() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_REGISTER_RESTORE_POP_ADDRESS: u32 = 0x0801_9B94;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_shared_loop_entry_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let full_startup_entry_reached_register_restore_pop = step_machine_until_current_instruction_address(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_REGISTER_RESTORE_POP_ADDRESS,
        524_288,
    );
    let staged_shared_loop_entry_reached_register_restore_pop = step_machine_until_current_instruction_address(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_REGISTER_RESTORE_POP_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_register_restore_pop);
    assert!(staged_shared_loop_entry_reached_register_restore_pop);
    let full_stack_pointer = full_startup_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let staged_stack_pointer = staged_shared_loop_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    assert_eq!(full_stack_pointer, 0x0300_7FC8);
    assert_eq!(staged_stack_pointer, 0x0300_7FE8);
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        0x0000_0000
    );
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer), 0x081D_D7C0);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer), 0x0000_0000);
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 4), 0x0000_088A);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer + 4), 0x0000_0000);
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 8), 0x0300_034C);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer + 8), 0x0000_0000);
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 12), 0x0000_0004);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer + 12), 0x0000_0000);
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 16), 0x0801_7E21);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer + 16), 0x0801_7E21);
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 20), 0x0000_0000);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer + 20), 0x0300_004C);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_shared_loop_entry_machine);
}

#[test]
fn owner_rom_startup_entry_shared_prepare_first_register_restore_pop_stack_words_already_differ_before_later_teardown_pops() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_FIRST_REGISTER_RESTORE_POP_ADDRESS: u32 = 0x0801_9B8C;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_shared_loop_entry_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let full_startup_entry_reached_first_register_restore_pop = step_machine_until_current_instruction_address(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_FIRST_REGISTER_RESTORE_POP_ADDRESS,
        524_288,
    );
    let staged_shared_loop_entry_reached_first_register_restore_pop = step_machine_until_current_instruction_address(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_FIRST_REGISTER_RESTORE_POP_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_first_register_restore_pop);
    assert!(staged_shared_loop_entry_reached_first_register_restore_pop);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_FIRST_REGISTER_RESTORE_POP_ADDRESS)
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_FIRST_REGISTER_RESTORE_POP_ADDRESS)
    );

    let full_stack_pointer = full_startup_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let staged_stack_pointer = staged_shared_loop_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    assert_eq!(full_stack_pointer, 0x0300_7FBC);
    assert_eq!(staged_stack_pointer, 0x0300_7FDC);
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0041
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_B035
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0000_0008
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0001
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E21
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_07C4
    );
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer), 0x0801_8B75);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer), 0x0000_0000);
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 4), 0x0000_0000);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer + 4), 0x0000_0000);
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 8), 0x0000_0000);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer + 8), 0x0000_0000);
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 12), 0x081D_D7C0);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer + 12), 0x0000_0000);
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 16), 0x0000_088A);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer + 16), 0x0000_0000);
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 20), 0x0300_034C);
    assert_eq!(read_word(&staged_shared_loop_entry_machine, staged_stack_pointer + 20), 0x0000_0000);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_shared_loop_entry_machine);
}

#[test]
fn owner_rom_startup_entry_shared_prepare_register_restore_pop_already_differs_from_the_staged_real_callback_surface_before_final_return_stack_pop() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_REGISTER_RESTORE_POP_ADDRESS: u32 = 0x0801_9B94;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_shared_loop_entry_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let full_startup_entry_reached_register_restore_pop = step_machine_until_current_instruction_address(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_REGISTER_RESTORE_POP_ADDRESS,
        524_288,
    );
    let staged_shared_loop_entry_reached_register_restore_pop = step_machine_until_current_instruction_address(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_REGISTER_RESTORE_POP_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_register_restore_pop);
    assert!(staged_shared_loop_entry_reached_register_restore_pop);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_REGISTER_RESTORE_POP_ADDRESS)
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_REGISTER_RESTORE_POP_ADDRESS)
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0041
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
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
        staged_shared_loop_entry_machine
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
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0001
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FC8
    );
    assert_eq!(
        staged_shared_loop_entry_machine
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
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_07C4
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1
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
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER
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
        0x0300_7FB8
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
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE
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
fn owner_rom_startup_entry_shared_prepare_teardown_already_differs_from_the_staged_real_callback_surface_before_prepare_return() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_STACK_POP_ADDRESS: u32 = 0x0801_9B96;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_shared_loop_entry_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let full_startup_entry_reached_prepare_return_stack_pop = step_machine_until_current_instruction_address(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_STACK_POP_ADDRESS,
        524_288,
    );
    let staged_shared_loop_entry_reached_prepare_return_stack_pop = step_machine_until_current_instruction_address(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_STACK_POP_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_prepare_return_stack_pop);
    assert!(staged_shared_loop_entry_reached_prepare_return_stack_pop);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_STACK_POP_ADDRESS)
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_STACK_POP_ADDRESS)
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0041
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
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
        staged_shared_loop_entry_machine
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
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0001
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FD8
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FF8
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E21
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_07C4
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1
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
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER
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
        0x0300_7FB8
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
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE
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
fn owner_rom_startup_entry_shared_prepare_return_already_differs_from_the_staged_real_callback_surface_before_callback_return() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_shared_loop_entry_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let full_startup_entry_reached_prepare_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS, 524_288);
    let staged_shared_loop_entry_reached_prepare_return = step_machine_until_current_instruction_address(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_prepare_return);
    assert!(staged_shared_loop_entry_reached_prepare_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS)
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS)
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0801_7E21
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0801_7E21
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0041
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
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
        staged_shared_loop_entry_machine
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
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0001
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
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E21
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_07C4
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1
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
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER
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
        0x0300_7FB8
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
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE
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
fn owner_rom_startup_entry_shared_callback_arm_return_still_carries_the_divergent_preserved_register_chain_from_shared_prepare_restore_pop() {
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_ADDRESS: u32 = OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS + 4;
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_BRANCH_OPCODE: u32 = 0xEAF8_8BE2;
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_RETURN_ADDRESS: u32 = 0x0800_07B8;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();

    let full_startup_entry_reached_callback_arm_return = step_machine_until_current_instruction_address(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_RETURN_ADDRESS,
        524_288,
    );

    assert!(full_startup_entry_reached_callback_arm_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_RETURN_ADDRESS)
    );

    let full_startup_entry_recent_control_transfer_report = full_startup_entry_machine.format_arm7tdmi_recent_control_transfer_report();

    assert!(full_startup_entry_recent_control_transfer_report.contains("recent control transfers:"));
    assert!(full_startup_entry_recent_control_transfer_report.contains(&format!(
        "Thumb 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS:08X}: 0x4778 -> Arm 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_ADDRESS:08X}"
    )));
    assert!(full_startup_entry_recent_control_transfer_report.contains(&format!(
        "Arm 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_ADDRESS:08X}: 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_BRANCH_OPCODE:08X} -> Arm 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS:08X}"
    )));

    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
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

    let full_preserved_register_value_sources =
        full_startup_entry_machine.format_arm7tdmi_register_value_sources_report("callback arm return preserved register value sources", &[4, 5, 6, 7]);

    assert!(full_preserved_register_value_sources.contains("callback arm return preserved register value sources:"));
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
    assert_no_pending_dma(&full_startup_entry_machine);
}

#[test]
fn owner_rom_startup_entry_shared_callback_branch_source_already_carries_the_divergent_preserved_register_surface_before_the_thumb_branch_executes(
) {
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_BRANCH_SOURCE_ADDRESS: u32 = 0x0801_7E22;
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_BRANCH_OPCODE: u16 = 0xFCA8;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_callback_machine = build_initialized_owner_rom_shared_loop_callback_machine();

    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_callback_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let full_startup_entry_reached_callback_branch_source = step_machine_until_current_instruction_address(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_BRANCH_SOURCE_ADDRESS,
        524_288,
    );
    let staged_callback_reached_callback_branch_source = step_machine_until_current_instruction_address(
        &mut staged_callback_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_BRANCH_SOURCE_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_callback_branch_source);
    assert!(staged_callback_reached_callback_branch_source);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_BRANCH_SOURCE_ADDRESS)
    );
    assert_eq!(
        staged_callback_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_BRANCH_SOURCE_ADDRESS)
    );

    let full_recent_control_transfer_report = full_startup_entry_machine.format_arm7tdmi_recent_control_transfer_report();
    let staged_recent_control_transfer_report = staged_callback_machine.format_arm7tdmi_recent_control_transfer_report();
    let full_preserved_register_value_sources =
        full_startup_entry_machine.format_arm7tdmi_register_value_sources_report("full callback branch source", &[4, 5, 6, 7]);
    let staged_preserved_register_value_sources =
        staged_callback_machine.format_arm7tdmi_register_value_sources_report("staged callback branch source", &[4, 5, 6, 7]);

    assert!(full_recent_control_transfer_report.contains("recent control transfers:"));
    assert!(!full_recent_control_transfer_report.contains(&format!(
        "Thumb 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_BRANCH_SOURCE_ADDRESS:08X}: 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_BRANCH_OPCODE:04X} -> Thumb 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS:08X}"
    )));
    assert!(staged_recent_control_transfer_report.contains("recent control transfers:"));
    assert!(!staged_recent_control_transfer_report.contains(&format!(
        "Thumb 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_BRANCH_SOURCE_ADDRESS:08X}: 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_BRANCH_OPCODE:04X} -> Thumb 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS:08X}"
    )));

    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&staged_callback_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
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
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_callback_machine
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
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );

    assert!(full_preserved_register_value_sources.contains("full callback branch source:"));
    assert!(full_preserved_register_value_sources.contains("r4=0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017E04: 0x4C09 r4 0x0203FFF8 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("r5=0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017CCA: 0x4D21 r5 0x0000007F -> 0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("r6=0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017BA2: 0x1C26 r6 0x03000BCC -> 0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("r7=0x00000004"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017BA0: 0x2704 r7 0x00000002 -> 0x00000004"));

    assert!(staged_preserved_register_value_sources.contains("staged callback branch source:"));
    assert!(staged_preserved_register_value_sources.contains("r4=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r5=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r6=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r7=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("  r4=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r5=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r6=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r7=0x00000000\n    none"));
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_callback_machine);
}

#[test]
fn owner_rom_startup_entry_shared_callback_thumb_stub_entry_already_carries_the_divergent_preserved_register_surface_before_the_bx_bridge_runs() {
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_callback_machine = build_initialized_owner_rom_shared_loop_callback_machine();

    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_callback_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let full_startup_entry_reached_callback_stub_entry =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS, 524_288);
    let staged_callback_reached_callback_stub_entry =
        step_machine_until_current_instruction_address(&mut staged_callback_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_callback_stub_entry);
    assert!(staged_callback_reached_callback_stub_entry);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS)
    );
    assert_eq!(
        staged_callback_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS)
    );

    let full_recent_control_transfer_report = full_startup_entry_machine.format_arm7tdmi_recent_control_transfer_report();
    let staged_recent_control_transfer_report = staged_callback_machine.format_arm7tdmi_recent_control_transfer_report();
    let full_preserved_register_value_sources =
        full_startup_entry_machine.format_arm7tdmi_register_value_sources_report("full callback thumb stub entry", &[4, 5, 6, 7]);
    let staged_preserved_register_value_sources =
        staged_callback_machine.format_arm7tdmi_register_value_sources_report("staged callback thumb stub entry", &[4, 5, 6, 7]);

    assert!(full_recent_control_transfer_report.contains("recent control transfers:"));
    assert!(full_recent_control_transfer_report.contains("Thumb 0x08017E22: 0xFCA8 -> Thumb 0x081DD774"));
    assert!(!full_recent_control_transfer_report.contains(&format!(
        "Thumb 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS:08X}: 0x4778 -> Arm 0x{:08X}",
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS + 4
    )));
    assert!(staged_recent_control_transfer_report.contains("recent control transfers:"));
    assert!(staged_recent_control_transfer_report.contains("Thumb 0x08017E22: 0xFCA8 -> Thumb 0x081DD774"));
    assert!(!staged_recent_control_transfer_report.contains(&format!(
        "Thumb 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS:08X}: 0x4778 -> Arm 0x{:08X}",
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS + 4
    )));

    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&staged_callback_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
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
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_callback_machine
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
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );

    assert!(full_preserved_register_value_sources.contains("full callback thumb stub entry:"));
    assert!(full_preserved_register_value_sources.contains("r4=0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("Thumb 0x08019B94: 0xBCF0 r4 0x00000000 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FC8 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017E04: 0x4C09 r4 0x0203FFF8 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("r5=0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FCC -> 0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017CCA: 0x4D21 r5 0x0000007F -> 0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("r6=0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FD0 -> 0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017BA2: 0x1C26 r6 0x03000BCC -> 0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("r7=0x00000004"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FD4 -> 0x00000004"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017BA0: 0x2704 r7 0x00000002 -> 0x00000004"));

    assert!(staged_preserved_register_value_sources.contains("staged callback thumb stub entry:"));
    assert!(staged_preserved_register_value_sources.contains("r4=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r5=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r6=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r7=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("  r4=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r5=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r6=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r7=0x00000000\n    none"));
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_callback_machine);
}

#[test]
fn owner_rom_startup_entry_shared_callback_arm_target_entry_already_carries_the_divergent_preserved_register_surface_before_the_arm_body_runs() {
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_ADDRESS: u32 = OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS + 4;
    const OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_BRANCH_OPCODE: u32 = 0xEAF8_8BE2;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_callback_machine = build_initialized_owner_rom_shared_loop_callback_machine();

    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_callback_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let full_startup_entry_reached_callback_arm_target = step_machine_until_current_instruction_address(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS,
        524_288,
    );
    let staged_callback_reached_callback_arm_target =
        step_machine_until_current_instruction_address(&mut staged_callback_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_callback_arm_target);
    assert!(staged_callback_reached_callback_arm_target);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS)
    );
    assert_eq!(
        staged_callback_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS)
    );

    let full_recent_control_transfer_report = full_startup_entry_machine.format_arm7tdmi_recent_control_transfer_report();
    let staged_recent_control_transfer_report = staged_callback_machine.format_arm7tdmi_recent_control_transfer_report();
    let full_preserved_register_value_sources =
        full_startup_entry_machine.format_arm7tdmi_register_value_sources_report("full callback arm target entry", &[4, 5, 6, 7]);
    let staged_preserved_register_value_sources =
        staged_callback_machine.format_arm7tdmi_register_value_sources_report("staged callback arm target entry", &[4, 5, 6, 7]);

    assert!(full_recent_control_transfer_report.contains("recent control transfers:"));
    assert!(full_recent_control_transfer_report.contains("Thumb 0x08017E22: 0xFCA8 -> Thumb 0x081DD774"));
    assert!(full_recent_control_transfer_report.contains(&format!(
        "Thumb 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS:08X}: 0x4778 -> Arm 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_ADDRESS:08X}"
    )));
    assert!(full_recent_control_transfer_report.contains(&format!(
        "Arm 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_ADDRESS:08X}: 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_BRANCH_OPCODE:08X} -> Arm 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS:08X}"
    )));
    assert!(staged_recent_control_transfer_report.contains("recent control transfers:"));
    assert!(staged_recent_control_transfer_report.contains("Thumb 0x08017E22: 0xFCA8 -> Thumb 0x081DD774"));
    assert!(staged_recent_control_transfer_report.contains(&format!(
        "Thumb 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS:08X}: 0x4778 -> Arm 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_ADDRESS:08X}"
    )));
    assert!(staged_recent_control_transfer_report.contains(&format!(
        "Arm 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_ADDRESS:08X}: 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_BRIDGE_BRANCH_OPCODE:08X} -> Arm 0x{OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_ARM_TARGET_ADDRESS:08X}"
    )));

    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&staged_callback_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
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
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_callback_machine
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
        staged_callback_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );

    assert!(full_preserved_register_value_sources.contains("full callback arm target entry:"));
    assert!(full_preserved_register_value_sources.contains("r4=0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("Thumb 0x08019B94: 0xBCF0 r4 0x00000000 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FC8 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("source write: Thumb 0x08019A64: store16 0x03007FC8 <- 0x0000D7C0"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017E04: 0x4C09 r4 0x0203FFF8 -> 0x081DD7C0"));
    assert!(full_preserved_register_value_sources.contains("r5=0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FCC -> 0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017CCA: 0x4D21 r5 0x0000007F -> 0x0000088A"));
    assert!(full_preserved_register_value_sources.contains("r6=0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FD0 -> 0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017BA2: 0x1C26 r6 0x03000BCC -> 0x0300034C"));
    assert!(full_preserved_register_value_sources.contains("r7=0x00000004"));
    assert!(full_preserved_register_value_sources.contains("source load: Thumb 0x08019B94: load32 0x03007FD4 -> 0x00000004"));
    assert!(full_preserved_register_value_sources.contains("source register source: Thumb 0x08017BA0: 0x2704 r7 0x00000002 -> 0x00000004"));

    assert!(staged_preserved_register_value_sources.contains("staged callback arm target entry:"));
    assert!(staged_preserved_register_value_sources.contains("r4=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r5=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r6=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("r7=0x00000000"));
    assert!(staged_preserved_register_value_sources.contains("  r4=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r5=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r6=0x00000000\n    none"));
    assert!(staged_preserved_register_value_sources.contains("  r7=0x00000000\n    none"));
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_callback_machine);
}

#[test]
fn owner_rom_startup_entry_callback_return_has_not_yet_converged_on_the_staged_real_callback_surface() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_shared_loop_entry_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let full_startup_entry_reached_callback_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let staged_shared_loop_entry_reached_callback_return = step_machine_until_current_instruction_address(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_callback_return);
    assert!(staged_shared_loop_entry_reached_callback_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0000_0096
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0801_7E25
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0400_0208
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0400_0208
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0300_0C7C
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0001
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
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E25
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_07C4
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1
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
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &staged_shared_loop_entry_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS
        ),
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER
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
        0x0300_7FD8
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
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_shared_loop_entry_machine);
}

#[test]
fn owner_rom_startup_entry_after_callback_return_reenters_shared_prepare_before_reaching_the_staged_tail_prepare_return_boundary() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS: u32 = 0x0801_9A6C;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_shared_loop_entry_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let full_startup_entry_reached_callback_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let staged_shared_loop_entry_reached_callback_return = step_machine_until_current_instruction_address(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_callback_return);
    assert!(staged_shared_loop_entry_reached_callback_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );

    let full_startup_entry_reached_shared_prepare_body =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS, 262_144);
    let staged_shared_loop_entry_reached_tail_prepare_return = step_machine_until_current_instruction_address(
        &mut staged_shared_loop_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
    );

    assert!(full_startup_entry_reached_shared_prepare_body);
    assert!(staged_shared_loop_entry_reached_tail_prepare_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS)
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS)
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0000_0096
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0300_0C0D
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_0000
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x0000_08C1
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_8B75
    );
    assert_eq!(
        staged_shared_loop_entry_machine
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
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(12)
            .unwrap(),
        0x0000_0001
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FC8
    );
    assert_eq!(
        staged_shared_loop_entry_machine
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
        staged_shared_loop_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7F2B
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&staged_shared_loop_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1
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
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER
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
        0x0300_7FD8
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
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        staged_shared_loop_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE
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
#[ignore = "diagnostic probe retained only while tightening owner-ROM startup-path regressions"]
fn owner_rom_startup_entry_reentered_shared_prepare_body_matches_the_staged_prepare_working_register_surface_but_not_the_staged_stack_or_callback_surface() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS: u32 = 0x0801_9A6C;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_shared_prepare_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut staged_shared_prepare_machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_shared_prepare_machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );
    staged_shared_prepare_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS + 4)
        })
        .unwrap();

    let full_startup_entry_reached_shared_prepare_body =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS, 524_288);
    let staged_shared_prepare_reached_shared_prepare_body =
        step_machine_until_current_instruction_address(&mut staged_shared_prepare_machine, OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_shared_prepare_body);
    assert!(staged_shared_prepare_reached_shared_prepare_body);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS)
    );
    assert_eq!(
        staged_shared_prepare_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS)
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0200_4C90
    );
    assert_eq!(
        staged_shared_prepare_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0200_4C90
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0x0000_0001
    );
    assert_eq!(
        staged_shared_prepare_machine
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
        0x081D_D7C0
    );
    assert_eq!(
        staged_shared_prepare_machine
            .arm7tdmi_register_file()
            .read_register(2)
            .unwrap(),
        0x081D_D7C0
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_B035
    );
    assert_eq!(
        staged_shared_prepare_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_B035
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FC8
    );
    assert_eq!(
        staged_shared_prepare_machine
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
        0x0801_7E28
    );
    assert_eq!(
        staged_shared_prepare_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E21
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&staged_shared_prepare_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &staged_shared_prepare_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS
        ),
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER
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
            &staged_shared_prepare_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS
        ),
        0x0000_0000
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_shared_prepare_machine);
}

#[test]
fn owner_rom_startup_entry_shared_prepare_entry_preserved_registers_already_differ_before_reentered_prepare_prologue_pushes_begin() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS: u32 = OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_shared_prepare_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut staged_shared_prepare_machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_shared_prepare_machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );
    staged_shared_prepare_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS + 4)
        })
        .unwrap();

    let full_startup_entry_reached_shared_prepare_entry =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS, 524_288);
    let staged_shared_prepare_reached_shared_prepare_entry =
        step_machine_until_current_instruction_address(&mut staged_shared_prepare_machine, OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_shared_prepare_entry);
    assert!(staged_shared_prepare_reached_shared_prepare_entry);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS)
    );
    assert_eq!(
        staged_shared_prepare_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_ENTRY_ADDRESS)
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&staged_shared_prepare_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS
    );
    assert_eq!(
        staged_shared_prepare_machine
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
        staged_shared_prepare_machine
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
        staged_shared_prepare_machine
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
        staged_shared_prepare_machine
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
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1
    );
    assert_eq!(
        staged_shared_prepare_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FDC
    );
    assert_eq!(
        staged_shared_prepare_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FFC
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_shared_prepare_machine);
}

#[test]
fn owner_rom_startup_entry_shared_prepare_body_stack_words_already_differ_before_reentered_teardown_pushes_begin() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS: u32 = 0x0801_9A6C;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_shared_prepare_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut staged_shared_prepare_machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_shared_prepare_machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );
    staged_shared_prepare_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS + 4)
        })
        .unwrap();

    let full_startup_entry_reached_shared_prepare_body =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS, 524_288);
    let staged_shared_prepare_reached_shared_prepare_body =
        step_machine_until_current_instruction_address(&mut staged_shared_prepare_machine, OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_shared_prepare_body);
    assert!(staged_shared_prepare_reached_shared_prepare_body);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS)
    );
    assert_eq!(
        staged_shared_prepare_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS)
    );

    let full_stack_pointer = full_startup_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let staged_stack_pointer = staged_shared_prepare_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    assert_eq!(full_stack_pointer, 0x0300_7FC8);
    assert_eq!(staged_stack_pointer, 0x0300_7FE8);
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&staged_shared_prepare_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&full_startup_entry_machine, full_stack_pointer),
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS
    );
    assert_eq!(read_word(&staged_shared_prepare_machine, staged_stack_pointer), 0x0000_0000);
    assert_eq!(
        read_word(&full_startup_entry_machine, full_stack_pointer + 4),
        OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET
    );
    assert_eq!(read_word(&staged_shared_prepare_machine, staged_stack_pointer + 4), 0x0000_0000);
    assert_eq!(
        read_word(&full_startup_entry_machine, full_stack_pointer + 8),
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS
    );
    assert_eq!(read_word(&staged_shared_prepare_machine, staged_stack_pointer + 8), 0x0000_0000);
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 12), 0x0000_0004);
    assert_eq!(read_word(&staged_shared_prepare_machine, staged_stack_pointer + 12), 0x0000_0000);
    assert_eq!(
        read_word(&full_startup_entry_machine, full_stack_pointer + 16),
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1
    );
    assert_eq!(
        read_word(&staged_shared_prepare_machine, staged_stack_pointer + 16),
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1
    );
    assert_eq!(read_word(&full_startup_entry_machine, full_stack_pointer + 20), 0x0000_0000);
    assert_eq!(read_word(&staged_shared_prepare_machine, staged_stack_pointer + 20), 0x0300_004C);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_shared_prepare_machine);
}

#[test]
fn owner_rom_startup_entry_reentered_shared_prepare_body_matches_the_staged_prepare_working_register_surface_but_retains_a_shallower_stack_and_a_cleared_callback_surface()
 {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS: u32 = 0x0801_9A6C;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers();
    let mut staged_shared_prepare_machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut staged_shared_prepare_machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut staged_shared_prepare_machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );
    staged_shared_prepare_machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS + 4)
        })
        .unwrap();

    let full_startup_entry_reached_shared_prepare_body =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS, 524_288);
    let staged_shared_prepare_reached_shared_prepare_body =
        step_machine_until_current_instruction_address(&mut staged_shared_prepare_machine, OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS, 262_144);

    assert!(full_startup_entry_reached_shared_prepare_body);
    assert!(staged_shared_prepare_reached_shared_prepare_body);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS)
    );
    assert_eq!(
        staged_shared_prepare_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_LOOP_PREPARE_BODY_ADDRESS)
    );
    for register_index in [0usize, 1usize, 2usize, 3usize] {
        assert_eq!(
            full_startup_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            staged_shared_prepare_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap()
        );
    }
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0x0200_4C90
    );
    assert_eq!(
        full_startup_entry_machine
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
        0x081D_D7C0
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        0x0801_B035
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        staged_shared_prepare_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap()
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0801_7E21
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FC8
    );
    assert_eq!(
        staged_shared_prepare_machine
            .arm7tdmi_register_file()
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
            .unwrap(),
        0x0300_7FE8
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&staged_shared_prepare_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(
            &staged_shared_prepare_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS
        ),
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER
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
            &staged_shared_prepare_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS
        ),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE
    );
    assert_eq!(
        staged_shared_prepare_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_shared_prepare_machine);
}
