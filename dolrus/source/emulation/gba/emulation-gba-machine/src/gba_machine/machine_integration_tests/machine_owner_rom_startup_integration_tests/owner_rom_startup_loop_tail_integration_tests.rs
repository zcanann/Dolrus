use super::super::super::GbaMachine;
use super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_word, write_halfword, write_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, OWNER_ROM_IO_IF_HALFWORD_ADDRESS,
    OWNER_ROM_IO_IME_HALFWORD_ADDRESS, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER,
    OWNER_ROM_RETURN_SENTINEL_ADDRESS, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP0_REPEAT_COUNTDOWN_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP1_REPEAT_COUNTDOWN_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP2_REPEAT_COUNTDOWN_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP3_REPEAT_COUNTDOWN_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_PRESSED_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_RELEASED_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_BASE_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_DESCRIPTOR_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_PENDING_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_TRANSFORM_FLAGS_BYTE_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_PRODUCER_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_MODE_TWO_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_RETURN_ADDRESS, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS,
    OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::owner_rom_startup_loop_test_support::{
    build_initialized_owner_rom_startup_loop_flag_service_to_tail_machine, build_initialized_owner_rom_startup_loop_tail_machine,
    build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers,
    build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_producer_and_callback_helpers, seed_owner_rom_shared_loop_callback_surface,
    seed_owner_rom_shared_loop_prepare_callback_node, seed_owner_rom_tail_prepare_context_and_output,
};
use super::owner_rom_startup_machine_state_support::{
    stage_owner_rom_no_bios_irq_handler_return_stub, step_machine_until_current_instruction_address,
    step_machine_until_current_instruction_address_with_machine_steps,
};
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX};
use emulation_gba_interrupts::GbaInterruptKind;

fn assert_owner_rom_shared_callback_surface_is_clear(machine: &GbaMachine) {
    assert_eq!(read_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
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
        read_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(read_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS), 0x0000_0000);
    assert_eq!(read_halfword(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS), 0x0000);
}

#[test]
fn owner_rom_startup_loop_iteration_returns_to_shared_loop_caller_with_updated_runtime_state() {
    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine(false, false, false);

    let reached_startup_loop_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 262_144);

    assert!(reached_startup_loop_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0001);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS), 0x0000_0200);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4), 0x0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6), 0x0000);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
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
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_loop_iteration_executes_the_real_shared_loop_prepare_and_callback_helpers_before_returning_to_the_shared_loop_caller() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS + 0x0000_0004;

    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let reached_startup_loop_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 262_144);

    assert!(reached_startup_loop_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_ADDRESS), 0x0000_0001);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER
    );
    assert_ne!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0001);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS), 0x0000_0200);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4), 0x0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6), 0x0000);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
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
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_loop_tail_prepare_keeps_the_shared_callback_surface_clear_after_running_the_real_shared_helpers_from_shared_loop_entry_state() {
    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    let reached_tail_prepare_return = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS, 262_144);

    assert!(reached_tail_prepare_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS)
    );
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
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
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
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_loop_iteration_keeps_the_shared_callback_surface_clear_after_running_the_real_shared_helpers_from_shared_loop_entry_state() {
    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    let reached_startup_loop_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 262_144);

    assert!(reached_startup_loop_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_owner_rom_shared_callback_surface_is_clear(&machine);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0001);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS), 0x0000_0200);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4), 0x0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6), 0x0000);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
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
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_shared_startup_loop_reenters_and_completes_second_iteration_with_the_shared_callback_surface_still_clear_after_running_the_real_shared_helpers() {
    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(false, false, false);

    let reached_first_startup_loop_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 262_144);

    assert!(reached_first_startup_loop_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_owner_rom_shared_callback_surface_is_clear(&machine);

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    let reached_second_startup_loop_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 262_144);

    assert!(reached_second_startup_loop_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_owner_rom_shared_callback_surface_is_clear(&machine);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0002);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS), 0x0000_0200);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4), 0x0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6), 0x0000);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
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
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_shared_startup_loop_reenters_and_completes_second_iteration_with_monotonic_runtime_state() {
    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine(false, false, false);

    let reached_first_startup_loop_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 262_144);

    assert!(reached_first_startup_loop_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    let reached_second_startup_loop_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 262_144);

    assert!(reached_second_startup_loop_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0002);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS), 0x0000_0200);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4), 0x0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6), 0x0000);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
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
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_loop_tail_machine_with_real_shared_loop_producer_and_callback_helpers_executes_the_real_startup_producer_helper_from_startup_loop_state() {
    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_producer_and_callback_helpers(false, false, false);

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_RETURN_SENTINEL_ADDRESS | 1)?;
            register_file.write_register(
                ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_PRODUCER_STUB_ADDRESS + 4,
            )
        })
        .unwrap();

    let reached_return_sentinel = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_RETURN_SENTINEL_ADDRESS, 262_144);

    assert!(reached_return_sentinel);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_RETURN_SENTINEL_ADDRESS)
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        OWNER_ROM_NON_MODE_TWO_STARTUP_ALLOCATION_POINTER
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
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_loop_flag_service_reaches_the_iteration_return_boundary_after_the_staged_no_bios_irq_handler_returns() {
    let mut machine = build_initialized_owner_rom_startup_loop_flag_service_to_tail_machine();
    stage_owner_rom_no_bios_irq_handler_return_stub(&mut machine);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0x70)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0000);
    write_halfword(&mut machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, 0xABCD);
    write_halfword(&mut machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, 0x1111);
    write_halfword(&mut machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, 0x2222);
    write_halfword(&mut machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, 0x0000);

    let reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(reached_flag_service_stop_boundary);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );

    let _stop_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
    );

    machine.request_game_pak_interrupt().unwrap();

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    let irq_entry_step_outcome = machine.step(6).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    write_halfword(&mut machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());

    let reached_startup_loop_iteration_return =
        step_machine_until_current_instruction_address_with_machine_steps(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 262_144, 1);

    assert!(reached_startup_loop_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(read_halfword(&machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS), 0xABCD);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS), 0x8304);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS), 0x2222);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0001);
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS), 0x0000_0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS), 0x0000_0200);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4), 0x0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6), 0x0000);
    assert!(
        machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000001)")
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_loop_tail_prepare_helper_executes_real_state_projection_before_tail_continues() {
    const OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS: u32 = 0x0300_1000;
    const OWNER_ROM_TAIL_PREPARE_OUTPUT_ADDRESS: u32 = 0x0300_1100;

    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine(true, false, false);

    seed_owner_rom_tail_prepare_context_and_output(&mut machine, OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS, OWNER_ROM_TAIL_PREPARE_OUTPUT_ADDRESS);
    write_word(&mut machine, 0x0400_0128, 0x0000_0000);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS, 0x00)
        .unwrap();

    let reached_tail_prepare_helper_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS, 262_144);

    assert!(reached_tail_prepare_helper_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS)
    );
    let tail_prepare_step_counter = machine
        .memory_map
        .read_u8(OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS + 0x0B)
        .unwrap();
    let tail_prepare_mode = machine
        .memory_map
        .read_u8(OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS)
        .unwrap();
    let tail_prepare_output_low = machine
        .memory_map
        .read_u8(OWNER_ROM_TAIL_PREPARE_OUTPUT_ADDRESS)
        .unwrap();
    let tail_prepare_output_high = machine
        .memory_map
        .read_u8(OWNER_ROM_TAIL_PREPARE_OUTPUT_ADDRESS + 1)
        .unwrap();
    let tail_prepare_gate = machine
        .memory_map
        .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
        .unwrap();
    assert_eq!(tail_prepare_step_counter, 0x11);
    assert_eq!(tail_prepare_mode, 0x00);
    assert_eq!(tail_prepare_output_low, 0x14);
    assert_eq!(tail_prepare_output_high, 0x51);
    assert_eq!(tail_prepare_gate, 0x80);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_loop_mode_two_helper_executes_real_pressed_group_latch_before_tail_continues() {
    const OWNER_ROM_MODE_TWO_FIRST_REPEAT_GROUP_MASK: u16 = 0x00C0;
    const OWNER_ROM_MODE_TWO_KEYINPUT_WITH_FIRST_REPEAT_GROUP_PRESSED: u16 = 0x033F;

    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine(false, true, false);

    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0000);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_PRESSED_MASK_HALFWORD_ADDRESS, 0xFFFF);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_RELEASED_MASK_HALFWORD_ADDRESS, 0xFFFF);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_MASK_HALFWORD_ADDRESS, 0x0000);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS, 0x03)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP0_REPEAT_COUNTDOWN_BYTE_ADDRESS, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP1_REPEAT_COUNTDOWN_BYTE_ADDRESS, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP2_REPEAT_COUNTDOWN_BYTE_ADDRESS, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP3_REPEAT_COUNTDOWN_BYTE_ADDRESS, 0x00)
        .unwrap();
    machine
        .memory_map
        .with_io_register_bank_mut(|register_bank| {
            register_bank.set_key_input_register_value(OWNER_ROM_MODE_TWO_KEYINPUT_WITH_FIRST_REPEAT_GROUP_PRESSED);
            Ok(())
        })
        .unwrap();

    let reached_mode_two_helper_return = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS, 262_144);

    assert!(reached_mode_two_helper_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS)
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS),
        OWNER_ROM_MODE_TWO_FIRST_REPEAT_GROUP_MASK
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_PRESSED_MASK_HALFWORD_ADDRESS),
        OWNER_ROM_MODE_TWO_FIRST_REPEAT_GROUP_MASK
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_RELEASED_MASK_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_MASK_HALFWORD_ADDRESS),
        OWNER_ROM_MODE_TWO_FIRST_REPEAT_GROUP_MASK
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP0_REPEAT_COUNTDOWN_BYTE_ADDRESS)
            .unwrap(),
        0x03
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP1_REPEAT_COUNTDOWN_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP2_REPEAT_COUNTDOWN_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP3_REPEAT_COUNTDOWN_BYTE_ADDRESS)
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
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_loop_tail_final_service_executes_real_mask_projection_before_iteration_returns() {
    const OWNER_ROM_TAIL_FINAL_SERVICE_PROJECTED_MASK: u32 = 0x0000_0068;

    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine(false, false, true);

    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0040);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, 0x0040);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_TRANSFORM_FLAGS_BYTE_ADDRESS, 0x24)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_BASE_MASK_HALFWORD_ADDRESS, 0x0008);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_PENDING_MASK_HALFWORD_ADDRESS, 0x0040);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_DESCRIPTOR_MASK_HALFWORD_ADDRESS, 0x00F0);

    let reached_tail_final_service_mode_two_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_MODE_TWO_RETURN_ADDRESS, 262_144);

    assert!(reached_tail_final_service_mode_two_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_MODE_TWO_RETURN_ADDRESS)
    );
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(0).unwrap(),
        OWNER_ROM_TAIL_FINAL_SERVICE_PROJECTED_MASK
    );
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 0x0000_0001);
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_PENDING_MASK_HALFWORD_ADDRESS),
        0x0040
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_DESCRIPTOR_MASK_HALFWORD_ADDRESS),
        0x00B0
    );

    let reached_tail_final_service_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_RETURN_ADDRESS, 262_144);

    assert!(reached_tail_final_service_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_RETURN_ADDRESS)
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_PENDING_MASK_HALFWORD_ADDRESS),
        0x0000
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_DESCRIPTOR_MASK_HALFWORD_ADDRESS),
        0x00B0
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_no_pending_dma(&machine);
}
