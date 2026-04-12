use super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_word, write_halfword, write_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS, OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP0_REPEAT_COUNTDOWN_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP1_REPEAT_COUNTDOWN_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP2_REPEAT_COUNTDOWN_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP3_REPEAT_COUNTDOWN_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_PRESSED_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_RELEASED_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_BASE_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_DESCRIPTOR_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_PENDING_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_TRANSFORM_FLAGS_BYTE_ADDRESS, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_MODE_TWO_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_RETURN_ADDRESS, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS,
    OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::owner_rom_startup_loop_test_support::{build_initialized_owner_rom_startup_loop_tail_machine, seed_owner_rom_tail_prepare_context_and_output};
use super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address;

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
