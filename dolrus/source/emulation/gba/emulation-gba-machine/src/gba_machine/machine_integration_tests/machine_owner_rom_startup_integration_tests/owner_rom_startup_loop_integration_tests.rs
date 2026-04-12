use super::super::super::GbaMachine;
use super::support::{
    OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_COUNTDOWN_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_OUTPUT_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_RELOAD_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_STATE_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_TRIGGER_MASK_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_ACCUMULATOR_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_DELTA_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_LIMIT_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_TARGET_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_TICK_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_ACCUMULATOR_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_DELTA_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_LIMIT_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_SHADOW_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_TARGET_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_TICK_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_ACCUMULATOR_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_DELTA_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_LIMIT_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_SHADOW_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TARGET_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TICK_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS, assert_no_pending_dma,
    build_owner_rom_test_cartridge, copy_owner_rom_startup_loop_first_service_bytes, copy_owner_rom_startup_loop_front_bytes,
    copy_owner_rom_startup_loop_second_service_bytes, copy_owner_rom_startup_loop_tail_bytes, copy_owner_rom_startup_mode_branch_bytes,
    initialize_owner_rom_shared_startup_loop_entry_state, read_halfword, read_word, step_machine_until_current_instruction_address, write_halfword,
    write_owner_rom_common_startup_scaffolding, write_owner_rom_startup_loop_front_return_stubs, write_owner_rom_startup_loop_tail_return_stubs,
};

#[test]
fn owner_rom_startup_loop_front_reaches_first_post_loop_helper_boundary() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    write_owner_rom_startup_loop_front_return_stubs(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144);
    let current_instruction_address = machine.runtime_state().unwrap().current_instruction_address();

    assert_eq!(current_instruction_address, Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS));
    assert!(reached_startup_loop_front_block_end);
    assert_eq!(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, 0x0801_7E1C);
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
fn owner_rom_startup_loop_iteration_returns_to_shared_loop_caller_with_updated_runtime_state() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_tail_bytes(&mut rom_bytes);
    write_owner_rom_startup_loop_front_return_stubs(&mut rom_bytes);
    write_owner_rom_startup_loop_tail_return_stubs(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);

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
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_tail_bytes(&mut rom_bytes);
    write_owner_rom_startup_loop_front_return_stubs(&mut rom_bytes);
    write_owner_rom_startup_loop_tail_return_stubs(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);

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
fn owner_rom_startup_loop_first_service_helper_executes_real_countdown_transition_inside_loop_front() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    write_owner_rom_startup_loop_front_return_stubs(&mut rom_bytes);
    copy_owner_rom_startup_loop_first_service_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS, 0x02)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_STATE_BYTE_ADDRESS, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_TRIGGER_MASK_BYTE_ADDRESS, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_OUTPUT_FLAG_BYTE_ADDRESS, 0x31)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_RELOAD_HALFWORD_ADDRESS, 0x0034);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_COUNTDOWN_HALFWORD_ADDRESS, 0x0001);

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_startup_loop_front_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_STATE_BYTE_ADDRESS)
            .unwrap(),
        0x02
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_COUNTDOWN_HALFWORD_ADDRESS), 0x0034);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_OUTPUT_FLAG_BYTE_ADDRESS)
            .unwrap()
            & 0x20,
        0x20
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x02
    );
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_loop_second_service_helper_executes_real_first_lane_transition_inside_loop_front() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    write_owner_rom_startup_loop_front_return_stubs(&mut rom_bytes);
    copy_owner_rom_startup_loop_second_service_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS, 0x04)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_LIMIT_BYTE_ADDRESS, 0x03)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_TICK_BYTE_ADDRESS, 0x02)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_ACCUMULATOR_HALFWORD_ADDRESS, 0x1234);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_TARGET_HALFWORD_ADDRESS, 0x5678);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_DELTA_HALFWORD_ADDRESS, 0x0000);

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_startup_loop_front_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_ACCUMULATOR_HALFWORD_ADDRESS),
        0x5678
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_TICK_BYTE_ADDRESS)
            .unwrap(),
        0x03
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS)
            .unwrap()
            & 0x04,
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
fn owner_rom_startup_loop_second_service_helper_executes_real_second_lane_transition_inside_loop_front() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    write_owner_rom_startup_loop_front_return_stubs(&mut rom_bytes);
    copy_owner_rom_startup_loop_second_service_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS, 0x08)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_LIMIT_BYTE_ADDRESS, 0x05)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_TICK_BYTE_ADDRESS, 0x04)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_ACCUMULATOR_HALFWORD_ADDRESS, 0x1234);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_SHADOW_HALFWORD_ADDRESS, 0xDEAD);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_TARGET_HALFWORD_ADDRESS, 0x2468);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_DELTA_HALFWORD_ADDRESS, 0x0000);

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_startup_loop_front_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_ACCUMULATOR_HALFWORD_ADDRESS),
        0x2468
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_SHADOW_HALFWORD_ADDRESS),
        0x2468
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_TICK_BYTE_ADDRESS)
            .unwrap(),
        0x05
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS)
            .unwrap()
            & 0x08,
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
fn owner_rom_startup_loop_second_service_helper_executes_real_third_lane_transition_inside_loop_front() {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    write_owner_rom_startup_loop_front_return_stubs(&mut rom_bytes);
    copy_owner_rom_startup_loop_second_service_bytes(&mut rom_bytes);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS, 0x10)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_LIMIT_BYTE_ADDRESS, 0x07)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TICK_BYTE_ADDRESS, 0x06)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_ACCUMULATOR_HALFWORD_ADDRESS, 0x1234);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_SHADOW_HALFWORD_ADDRESS, 0xDEAD);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TARGET_HALFWORD_ADDRESS, 0x0000);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_DELTA_HALFWORD_ADDRESS, 0x0000);

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_startup_loop_front_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_ACCUMULATOR_HALFWORD_ADDRESS),
        0x0000
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_SHADOW_HALFWORD_ADDRESS),
        0x0000
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TICK_BYTE_ADDRESS)
            .unwrap(),
        0x07
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS)
            .unwrap()
            & 0x10,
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
