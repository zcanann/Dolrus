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
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TICK_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_ACCUMULATOR_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_DELTA_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_LIMIT_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_TARGET_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_TICK_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_ACCUMULATOR_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_DELTA_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_LIMIT_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_TARGET_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_TICK_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_CONTEXT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_OUTPUT_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP0_REPEAT_COUNTDOWN_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP1_REPEAT_COUNTDOWN_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP2_REPEAT_COUNTDOWN_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP3_REPEAT_COUNTDOWN_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_PRESSED_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_RELEASED_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
    assert_no_pending_dma, build_owner_rom_test_cartridge, copy_owner_rom_mode_two_entry_bytes, copy_owner_rom_startup_loop_first_service_bytes,
    copy_owner_rom_startup_loop_front_bytes, copy_owner_rom_startup_loop_second_service_bytes, copy_owner_rom_startup_loop_tail_bytes,
    copy_owner_rom_startup_loop_tail_prepare_bytes, copy_owner_rom_startup_mode_branch_bytes, initialize_owner_rom_shared_startup_loop_entry_state,
    read_halfword, read_word, step_machine_until_current_instruction_address, write_halfword, write_owner_rom_common_startup_scaffolding,
    write_owner_rom_startup_loop_front_return_stubs, write_owner_rom_startup_loop_tail_return_stubs, write_word,
};

struct OwnerRomSecondServiceLaneTransitionCase {
    active_flag_mask: u8,
    limit_address: u32,
    tick_address: u32,
    accumulator_address: u32,
    shadow_address: Option<u32>,
    target_address: u32,
    delta_address: u32,
    seed_limit: u8,
    seed_tick: u8,
    seed_accumulator: u16,
    seed_shadow: Option<u16>,
    seed_target: u16,
    expected_accumulator: u16,
    expected_shadow: Option<u16>,
    expected_tick: u8,
}

fn build_initialized_owner_rom_startup_loop_front_machine(
    include_first_service_bytes: bool,
    include_second_service_bytes: bool,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    write_owner_rom_startup_loop_front_return_stubs(&mut rom_bytes);
    if include_first_service_bytes {
        copy_owner_rom_startup_loop_first_service_bytes(&mut rom_bytes);
    }
    if include_second_service_bytes {
        copy_owner_rom_startup_loop_second_service_bytes(&mut rom_bytes);
    }
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
}

fn build_initialized_owner_rom_startup_loop_tail_machine(
    include_tail_prepare_bytes: bool,
    include_mode_two_entry_bytes: bool,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_tail_bytes(&mut rom_bytes);
    write_owner_rom_startup_loop_front_return_stubs(&mut rom_bytes);
    write_owner_rom_startup_loop_tail_return_stubs(&mut rom_bytes);
    if include_tail_prepare_bytes {
        copy_owner_rom_startup_loop_tail_prepare_bytes(&mut rom_bytes);
    }
    if include_mode_two_entry_bytes {
        copy_owner_rom_mode_two_entry_bytes(&mut rom_bytes);
    }
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
}

fn assert_owner_rom_second_service_lane_transition(lane_transition_case: OwnerRomSecondServiceLaneTransitionCase) {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, true);

    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS, lane_transition_case.active_flag_mask)
        .unwrap();
    machine
        .memory_map
        .write_u8(lane_transition_case.limit_address, lane_transition_case.seed_limit)
        .unwrap();
    machine
        .memory_map
        .write_u8(lane_transition_case.tick_address, lane_transition_case.seed_tick)
        .unwrap();
    write_halfword(&mut machine, lane_transition_case.accumulator_address, lane_transition_case.seed_accumulator);
    if let Some(shadow_address) = lane_transition_case.shadow_address {
        write_halfword(&mut machine, shadow_address, lane_transition_case.seed_shadow.unwrap());
    }
    write_halfword(&mut machine, lane_transition_case.target_address, lane_transition_case.seed_target);
    write_halfword(&mut machine, lane_transition_case.delta_address, 0x0000);

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_startup_loop_front_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        read_halfword(&machine, lane_transition_case.accumulator_address),
        lane_transition_case.expected_accumulator
    );
    if let Some(shadow_address) = lane_transition_case.shadow_address {
        assert_eq!(read_halfword(&machine, shadow_address), lane_transition_case.expected_shadow.unwrap());
    }
    assert_eq!(
        machine
            .memory_map
            .read_u8(lane_transition_case.tick_address)
            .unwrap(),
        lane_transition_case.expected_tick
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS)
            .unwrap()
            & lane_transition_case.active_flag_mask,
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
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(true, false);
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
    assert_owner_rom_second_service_lane_transition(OwnerRomSecondServiceLaneTransitionCase {
        active_flag_mask: 0x04,
        limit_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_LIMIT_BYTE_ADDRESS,
        tick_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_TICK_BYTE_ADDRESS,
        accumulator_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_ACCUMULATOR_HALFWORD_ADDRESS,
        shadow_address: None,
        target_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_TARGET_HALFWORD_ADDRESS,
        delta_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_DELTA_HALFWORD_ADDRESS,
        seed_limit: 0x03,
        seed_tick: 0x02,
        seed_accumulator: 0x1234,
        seed_shadow: None,
        seed_target: 0x5678,
        expected_accumulator: 0x5678,
        expected_shadow: None,
        expected_tick: 0x03,
    });
}

#[test]
fn owner_rom_startup_loop_second_service_helper_executes_real_second_lane_transition_inside_loop_front() {
    assert_owner_rom_second_service_lane_transition(OwnerRomSecondServiceLaneTransitionCase {
        active_flag_mask: 0x08,
        limit_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_LIMIT_BYTE_ADDRESS,
        tick_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_TICK_BYTE_ADDRESS,
        accumulator_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_ACCUMULATOR_HALFWORD_ADDRESS,
        shadow_address: Some(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_SHADOW_HALFWORD_ADDRESS),
        target_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_TARGET_HALFWORD_ADDRESS,
        delta_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_DELTA_HALFWORD_ADDRESS,
        seed_limit: 0x05,
        seed_tick: 0x04,
        seed_accumulator: 0x1234,
        seed_shadow: Some(0xDEAD),
        seed_target: 0x2468,
        expected_accumulator: 0x2468,
        expected_shadow: Some(0x2468),
        expected_tick: 0x05,
    });
}

#[test]
fn owner_rom_startup_loop_second_service_helper_executes_real_third_lane_transition_inside_loop_front() {
    assert_owner_rom_second_service_lane_transition(OwnerRomSecondServiceLaneTransitionCase {
        active_flag_mask: 0x10,
        limit_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_LIMIT_BYTE_ADDRESS,
        tick_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TICK_BYTE_ADDRESS,
        accumulator_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_ACCUMULATOR_HALFWORD_ADDRESS,
        shadow_address: Some(OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_SHADOW_HALFWORD_ADDRESS),
        target_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TARGET_HALFWORD_ADDRESS,
        delta_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_DELTA_HALFWORD_ADDRESS,
        seed_limit: 0x07,
        seed_tick: 0x06,
        seed_accumulator: 0x1234,
        seed_shadow: Some(0xDEAD),
        seed_target: 0x0000,
        expected_accumulator: 0x0000,
        expected_shadow: Some(0x0000),
        expected_tick: 0x07,
    });
}

#[test]
fn owner_rom_startup_loop_second_service_helper_executes_real_fourth_lane_transition_inside_loop_front() {
    assert_owner_rom_second_service_lane_transition(OwnerRomSecondServiceLaneTransitionCase {
        active_flag_mask: 0x20,
        limit_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_LIMIT_BYTE_ADDRESS,
        tick_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_TICK_BYTE_ADDRESS,
        accumulator_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_ACCUMULATOR_HALFWORD_ADDRESS,
        shadow_address: None,
        target_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_TARGET_HALFWORD_ADDRESS,
        delta_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_DELTA_HALFWORD_ADDRESS,
        seed_limit: 0x09,
        seed_tick: 0x08,
        seed_accumulator: 0x1234,
        seed_shadow: None,
        seed_target: 0x1357,
        expected_accumulator: 0x1357,
        expected_shadow: None,
        expected_tick: 0x09,
    });
}

#[test]
fn owner_rom_startup_loop_second_service_helper_executes_real_fifth_lane_transition_inside_loop_front() {
    assert_owner_rom_second_service_lane_transition(OwnerRomSecondServiceLaneTransitionCase {
        active_flag_mask: 0x40,
        limit_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_LIMIT_BYTE_ADDRESS,
        tick_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_TICK_BYTE_ADDRESS,
        accumulator_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_ACCUMULATOR_HALFWORD_ADDRESS,
        shadow_address: None,
        target_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_TARGET_HALFWORD_ADDRESS,
        delta_address: OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_DELTA_HALFWORD_ADDRESS,
        seed_limit: 0x0A,
        seed_tick: 0x09,
        seed_accumulator: 0x1234,
        seed_shadow: None,
        seed_target: 0x0246,
        expected_accumulator: 0x0246,
        expected_shadow: None,
        expected_tick: 0x0A,
    });
}

#[test]
fn owner_rom_startup_loop_tail_prepare_helper_executes_real_state_projection_before_tail_continues() {
    const OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS: u32 = 0x0300_1000;
    const OWNER_ROM_TAIL_PREPARE_OUTPUT_ADDRESS: u32 = 0x0300_1100;
    const OWNER_ROM_TAIL_PREPARE_MODE_BYTE_OFFSET: u32 = 0;
    const OWNER_ROM_TAIL_PREPARE_STATE_BYTE_OFFSET: u32 = 1;
    const OWNER_ROM_TAIL_PREPARE_LOW_NIBBLE_SOURCE_BYTE_OFFSET: u32 = 2;
    const OWNER_ROM_TAIL_PREPARE_HIGH_NIBBLE_SOURCE_BYTE_OFFSET: u32 = 3;
    const OWNER_ROM_TAIL_PREPARE_FLAG_SOURCE_BYTE_OFFSET: u32 = 7;
    const OWNER_ROM_TAIL_PREPARE_PROGRESS_SOURCE_BYTE_OFFSET: u32 = 8;
    const OWNER_ROM_TAIL_PREPARE_STEP_COUNTER_BYTE_OFFSET: u32 = 0x0B;
    const OWNER_ROM_TAIL_PREPARE_GATE_WORD_OFFSET: u32 = 0x18;

    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine(true, false);

    write_word(
        &mut machine,
        OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_CONTEXT_POINTER_SLOT_ADDRESS,
        OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS,
    );
    write_word(
        &mut machine,
        OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_OUTPUT_POINTER_SLOT_ADDRESS,
        OWNER_ROM_TAIL_PREPARE_OUTPUT_ADDRESS,
    );
    machine
        .memory_map
        .write_u8(OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS + OWNER_ROM_TAIL_PREPARE_MODE_BYTE_OFFSET, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS + OWNER_ROM_TAIL_PREPARE_STATE_BYTE_OFFSET, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(
            OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS + OWNER_ROM_TAIL_PREPARE_LOW_NIBBLE_SOURCE_BYTE_OFFSET,
            0x01,
        )
        .unwrap();
    machine
        .memory_map
        .write_u8(
            OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS + OWNER_ROM_TAIL_PREPARE_HIGH_NIBBLE_SOURCE_BYTE_OFFSET,
            0x02,
        )
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS + OWNER_ROM_TAIL_PREPARE_FLAG_SOURCE_BYTE_OFFSET, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(
            OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS + OWNER_ROM_TAIL_PREPARE_PROGRESS_SOURCE_BYTE_OFFSET,
            0x08,
        )
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS + OWNER_ROM_TAIL_PREPARE_STEP_COUNTER_BYTE_OFFSET, 0x10)
        .unwrap();
    write_word(
        &mut machine,
        OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS + OWNER_ROM_TAIL_PREPARE_GATE_WORD_OFFSET,
        0x0000_0017,
    );
    machine
        .memory_map
        .write_u8(OWNER_ROM_TAIL_PREPARE_OUTPUT_ADDRESS, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(OWNER_ROM_TAIL_PREPARE_OUTPUT_ADDRESS + 1, 0x00)
        .unwrap();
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
        .read_u8(OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS + OWNER_ROM_TAIL_PREPARE_STEP_COUNTER_BYTE_OFFSET)
        .unwrap();
    let tail_prepare_mode = machine
        .memory_map
        .read_u8(OWNER_ROM_TAIL_PREPARE_CONTEXT_ADDRESS + OWNER_ROM_TAIL_PREPARE_MODE_BYTE_OFFSET)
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

    let mut machine = build_initialized_owner_rom_startup_loop_tail_machine(false, true);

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
