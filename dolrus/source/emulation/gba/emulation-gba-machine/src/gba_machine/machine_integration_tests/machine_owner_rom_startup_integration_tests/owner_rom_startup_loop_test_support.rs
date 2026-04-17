use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX};

use super::super::super::GbaMachine;
use super::super::machine_test_support::{assert_no_pending_dma, read_halfword, write_halfword, write_word};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_CONTEXT_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_OUTPUT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_CONTEXT_BASE_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_PROGRAM_STATUS_REGISTER_WORD_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_NEXT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_STUB_ADDRESS, OWNER_ROM_STARTUP_STACK_POINTER,
    OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::owner_rom_startup_machine_state_support::{
    initialize_owner_rom_shared_startup_loop_entry_state, seed_owner_rom_shared_startup_loop_entry_waitstate_surface,
    step_machine_until_current_instruction_address,
};
use super::owner_rom_startup_rom_support::{
    build_owner_rom_test_cartridge, copy_owner_rom_mode_two_entry_bytes, copy_owner_rom_shared_startup_loop_callback_arm_target_bytes,
    copy_owner_rom_shared_startup_loop_callback_entry_bytes, copy_owner_rom_shared_startup_loop_prepare_bytes,
    copy_owner_rom_shared_startup_loop_prepare_callback_dispatch_bytes, copy_owner_rom_shared_startup_loop_prepare_producer_bytes,
    copy_owner_rom_startup_loop_first_service_bytes, copy_owner_rom_startup_loop_flag_service_bytes,
    copy_owner_rom_startup_loop_flag_service_sound_bias_helper_bytes, copy_owner_rom_startup_loop_front_bytes,
    copy_owner_rom_startup_loop_optional_service_bytes, copy_owner_rom_startup_loop_second_service_bytes, copy_owner_rom_startup_loop_tail_bytes,
    copy_owner_rom_startup_loop_tail_final_service_bytes, copy_owner_rom_startup_loop_tail_prepare_bytes, copy_owner_rom_startup_mode_branch_bytes,
    write_owner_rom_common_startup_scaffolding, write_owner_rom_non_mode_two_startup_descriptor_bytes, write_owner_rom_return_stub_to_rom,
};

pub(super) struct OwnerRomSecondServiceLaneTransitionCase {
    pub(super) active_flag_mask: u8,
    pub(super) limit_address: u32,
    pub(super) tick_address: u32,
    pub(super) accumulator_address: u32,
    pub(super) shadow_address: Option<u32>,
    pub(super) target_address: u32,
    pub(super) delta_address: u32,
    pub(super) seed_limit: u8,
    pub(super) seed_tick: u8,
    pub(super) seed_accumulator: u16,
    pub(super) seed_shadow: Option<u16>,
    pub(super) seed_target: u16,
    pub(super) expected_accumulator: u16,
    pub(super) expected_shadow: Option<u16>,
    pub(super) expected_tick: u8,
}

pub(super) fn build_initialized_owner_rom_startup_loop_front_machine(
    include_first_service_bytes: bool,
    include_second_service_bytes: bool,
    include_optional_service_bytes: bool,
    include_flag_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_front_machine_internal(
        include_first_service_bytes,
        include_second_service_bytes,
        include_optional_service_bytes,
        include_flag_service_bytes,
        false,
        false,
        false,
    )
}

pub(super) fn build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(
    include_first_service_bytes: bool,
    include_second_service_bytes: bool,
    include_optional_service_bytes: bool,
    include_flag_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_front_machine_internal(
        include_first_service_bytes,
        include_second_service_bytes,
        include_optional_service_bytes,
        include_flag_service_bytes,
        true,
        false,
        false,
    )
}

pub(super) fn build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers_and_startup_waitstate_surface(
    include_first_service_bytes: bool,
    include_second_service_bytes: bool,
    include_optional_service_bytes: bool,
    include_flag_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_front_machine_internal(
        include_first_service_bytes,
        include_second_service_bytes,
        include_optional_service_bytes,
        include_flag_service_bytes,
        true,
        false,
        true,
    )
}

fn build_initialized_owner_rom_startup_loop_front_machine_internal(
    include_first_service_bytes: bool,
    include_second_service_bytes: bool,
    include_optional_service_bytes: bool,
    include_flag_service_bytes: bool,
    use_real_shared_loop_helpers: bool,
    include_real_shared_loop_prepare_producer_helper: bool,
    include_startup_waitstate_surface: bool,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    if use_real_shared_loop_helpers {
        if include_real_shared_loop_prepare_producer_helper {
            copy_owner_rom_shared_startup_loop_prepare_producer_bytes(&mut rom_bytes);
        }
        copy_owner_rom_shared_startup_loop_prepare_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_prepare_callback_dispatch_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_callback_entry_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_callback_arm_target_bytes(&mut rom_bytes);
    } else {
        write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS);
        write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS);
    }
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS);
    if include_first_service_bytes {
        copy_owner_rom_startup_loop_first_service_bytes(&mut rom_bytes);
    }
    if include_second_service_bytes {
        copy_owner_rom_startup_loop_second_service_bytes(&mut rom_bytes);
    }
    if include_optional_service_bytes {
        copy_owner_rom_startup_loop_optional_service_bytes(&mut rom_bytes);
    }
    if include_flag_service_bytes {
        copy_owner_rom_startup_loop_flag_service_bytes(&mut rom_bytes);
        copy_owner_rom_startup_loop_flag_service_sound_bias_helper_bytes(&mut rom_bytes);
    }
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    if include_real_shared_loop_prepare_producer_helper {
        write_owner_rom_non_mode_two_startup_descriptor_bytes(&mut rom_bytes);
    }
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    if include_startup_waitstate_surface {
        seed_owner_rom_shared_startup_loop_entry_waitstate_surface(&mut machine);
    }
    machine
}

pub(super) fn build_initialized_owner_rom_shared_loop_prepare_machine() -> GbaMachine {
    build_initialized_owner_rom_shared_loop_prepare_machine_internal(false, false)
}

pub(super) fn build_initialized_owner_rom_shared_loop_prepare_machine_with_real_producer_helper() -> GbaMachine {
    build_initialized_owner_rom_shared_loop_prepare_machine_internal(true, false)
}

pub(super) fn build_initialized_owner_rom_shared_loop_prepare_machine_with_real_producer_and_callback_helpers() -> GbaMachine {
    build_initialized_owner_rom_shared_loop_prepare_machine_internal(true, true)
}

pub(super) fn build_initialized_owner_rom_shared_loop_callback_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_shared_startup_loop_callback_entry_bytes(&mut rom_bytes);
    copy_owner_rom_shared_startup_loop_callback_arm_target_bytes(&mut rom_bytes);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
}

fn build_initialized_owner_rom_shared_loop_prepare_machine_internal(
    include_real_producer_helper: bool,
    include_real_callback_helper: bool,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    if include_real_producer_helper {
        copy_owner_rom_shared_startup_loop_prepare_producer_bytes(&mut rom_bytes);
    }
    copy_owner_rom_shared_startup_loop_prepare_bytes(&mut rom_bytes);
    copy_owner_rom_shared_startup_loop_prepare_callback_dispatch_bytes(&mut rom_bytes);
    if include_real_callback_helper {
        copy_owner_rom_shared_startup_loop_callback_entry_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_callback_arm_target_bytes(&mut rom_bytes);
    } else {
        write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS);
    }
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    if include_real_producer_helper {
        write_owner_rom_non_mode_two_startup_descriptor_bytes(&mut rom_bytes);
    }
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
}

pub(super) fn build_initialized_owner_rom_startup_loop_tail_machine(
    include_tail_prepare_bytes: bool,
    include_mode_two_entry_bytes: bool,
    include_tail_final_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_tail_machine_internal(
        include_tail_prepare_bytes,
        include_mode_two_entry_bytes,
        include_tail_final_service_bytes,
        false,
        false,
    )
}

pub(super) fn build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_helpers(
    include_tail_prepare_bytes: bool,
    include_mode_two_entry_bytes: bool,
    include_tail_final_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_tail_machine_internal(
        include_tail_prepare_bytes,
        include_mode_two_entry_bytes,
        include_tail_final_service_bytes,
        true,
        false,
    )
}

pub(super) fn build_initialized_owner_rom_startup_loop_tail_machine_with_real_shared_loop_producer_and_callback_helpers(
    include_tail_prepare_bytes: bool,
    include_mode_two_entry_bytes: bool,
    include_tail_final_service_bytes: bool,
) -> GbaMachine {
    build_initialized_owner_rom_startup_loop_tail_machine_internal(
        include_tail_prepare_bytes,
        include_mode_two_entry_bytes,
        include_tail_final_service_bytes,
        true,
        true,
    )
}

fn build_initialized_owner_rom_startup_loop_tail_machine_internal(
    include_tail_prepare_bytes: bool,
    include_mode_two_entry_bytes: bool,
    include_tail_final_service_bytes: bool,
    use_real_shared_loop_helpers: bool,
    include_real_shared_loop_prepare_producer_helper: bool,
) -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_tail_bytes(&mut rom_bytes);
    if use_real_shared_loop_helpers {
        if include_real_shared_loop_prepare_producer_helper {
            copy_owner_rom_shared_startup_loop_prepare_producer_bytes(&mut rom_bytes);
        }
        copy_owner_rom_shared_startup_loop_prepare_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_prepare_callback_dispatch_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_callback_entry_bytes(&mut rom_bytes);
        copy_owner_rom_shared_startup_loop_callback_arm_target_bytes(&mut rom_bytes);
    } else {
        write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS);
        write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS);
    }
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_STUB_ADDRESS);
    if include_tail_prepare_bytes {
        copy_owner_rom_startup_loop_tail_prepare_bytes(&mut rom_bytes);
    }
    if include_mode_two_entry_bytes {
        copy_owner_rom_mode_two_entry_bytes(&mut rom_bytes);
    }
    if include_tail_final_service_bytes {
        copy_owner_rom_startup_loop_tail_final_service_bytes(&mut rom_bytes);
    }
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    if include_real_shared_loop_prepare_producer_helper {
        write_owner_rom_non_mode_two_startup_descriptor_bytes(&mut rom_bytes);
    }
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
}

pub(super) fn build_initialized_owner_rom_startup_loop_flag_service_to_tail_machine() -> GbaMachine {
    let mut machine = GbaMachine::new().unwrap();
    let mut rom_bytes = build_owner_rom_test_cartridge();

    copy_owner_rom_startup_mode_branch_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_front_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_flag_service_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_flag_service_sound_bias_helper_bytes(&mut rom_bytes);
    copy_owner_rom_startup_loop_tail_bytes(&mut rom_bytes);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_FINAL_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_SECOND_SERVICE_CLEAR_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_GATE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_EXTERNAL_SET_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_OPTIONAL_SERVICE_CALLBACK_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_MODE_TWO_ENTRY_STUB_ADDRESS);
    write_owner_rom_return_stub_to_rom(&mut rom_bytes, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_STUB_ADDRESS);
    write_owner_rom_common_startup_scaffolding(&mut rom_bytes);
    machine.load_cartridge_rom_bytes(&rom_bytes).unwrap();

    initialize_owner_rom_shared_startup_loop_entry_state(&mut machine);
    machine
}

pub(super) fn assert_owner_rom_second_service_lane_transition(lane_transition_case: OwnerRomSecondServiceLaneTransitionCase) {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, true, false, false);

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
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_no_pending_dma(&machine);
}

pub(super) fn seed_owner_rom_tail_prepare_context_and_output(
    machine: &mut GbaMachine,
    context_address: u32,
    output_address: u32,
) {
    const OWNER_ROM_TAIL_PREPARE_MODE_BYTE_OFFSET: u32 = 0;
    const OWNER_ROM_TAIL_PREPARE_STATE_BYTE_OFFSET: u32 = 1;
    const OWNER_ROM_TAIL_PREPARE_LOW_NIBBLE_SOURCE_BYTE_OFFSET: u32 = 2;
    const OWNER_ROM_TAIL_PREPARE_HIGH_NIBBLE_SOURCE_BYTE_OFFSET: u32 = 3;
    const OWNER_ROM_TAIL_PREPARE_FLAG_SOURCE_BYTE_OFFSET: u32 = 7;
    const OWNER_ROM_TAIL_PREPARE_PROGRESS_SOURCE_BYTE_OFFSET: u32 = 8;
    const OWNER_ROM_TAIL_PREPARE_STEP_COUNTER_BYTE_OFFSET: u32 = 0x0B;
    const OWNER_ROM_TAIL_PREPARE_GATE_WORD_OFFSET: u32 = 0x18;

    write_word(machine, OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_CONTEXT_POINTER_SLOT_ADDRESS, context_address);
    write_word(machine, OWNER_ROM_RUNTIME_LOOP_TAIL_PREPARE_OUTPUT_POINTER_SLOT_ADDRESS, output_address);
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_MODE_BYTE_OFFSET, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_STATE_BYTE_OFFSET, 0x00)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_LOW_NIBBLE_SOURCE_BYTE_OFFSET, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_HIGH_NIBBLE_SOURCE_BYTE_OFFSET, 0x02)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_FLAG_SOURCE_BYTE_OFFSET, 0x01)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_PROGRESS_SOURCE_BYTE_OFFSET, 0x08)
        .unwrap();
    machine
        .memory_map
        .write_u8(context_address + OWNER_ROM_TAIL_PREPARE_STEP_COUNTER_BYTE_OFFSET, 0x10)
        .unwrap();
    write_word(machine, context_address + OWNER_ROM_TAIL_PREPARE_GATE_WORD_OFFSET, 0x0000_0017);
    machine.memory_map.write_u8(output_address, 0x00).unwrap();
    machine.memory_map.write_u8(output_address + 1, 0x00).unwrap();
}

pub(super) fn seed_owner_rom_shared_loop_prepare_callback_node(
    machine: &mut GbaMachine,
    node_address: u32,
    callback_descriptor_address: u32,
) {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_FLAGS_HALFWORD_OFFSET: u32 = 0x0000_0002;
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_OFFSET: u32 = 0x0000_0004;
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_NEXT_POINTER_WORD_OFFSET: u32 = 0x0000_0010;
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_DESCRIPTOR_POINTER_WORD_OFFSET: u32 = 0x0000_0018;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ARGUMENT_OFFSET_HALFWORD_OFFSET: u32 = 0x0000_0008;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_CALLBACK_POINTER_WORD_OFFSET: u32 = 0x0000_000C;

    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS, node_address);
    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_NEXT_POINTER_SLOT_ADDRESS, 0x0000_0000);
    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS, 0x0000_0000);
    write_halfword(machine, node_address + OWNER_ROM_SHARED_LOOP_PREPARE_NODE_FLAGS_HALFWORD_OFFSET, 0x0001);
    write_word(
        machine,
        node_address + OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_OFFSET,
        0x0000_0000,
    );
    write_word(machine, node_address + OWNER_ROM_SHARED_LOOP_PREPARE_NODE_NEXT_POINTER_WORD_OFFSET, 0x0000_0000);
    write_word(
        machine,
        node_address + OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_DESCRIPTOR_POINTER_WORD_OFFSET,
        callback_descriptor_address,
    );
    write_halfword(
        machine,
        callback_descriptor_address + OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ARGUMENT_OFFSET_HALFWORD_OFFSET,
        0x0000,
    );
    write_word(
        machine,
        callback_descriptor_address + OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_CALLBACK_POINTER_WORD_OFFSET,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_STUB_ADDRESS | 1,
    );
}

pub(super) fn seed_owner_rom_shared_loop_callback_surface(
    machine: &mut GbaMachine,
    callback_pointer: u32,
    alternate_stack_pointer: u32,
    callback_gate_byte: u8,
) {
    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS, callback_pointer);
    write_halfword(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS, 0x0096);
    write_word(
        machine,
        OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS,
        alternate_stack_pointer,
    );
    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS, 0x0000_0000);
    write_word(machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS, 0x0000_0000);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS, callback_gate_byte)
        .unwrap();
}

pub(super) fn seed_owner_rom_shared_loop_callback_saved_context_surface(
    machine: &mut GbaMachine,
    callback_pointer: u32,
    alternate_stack_pointer: u32,
    restored_context_return_address: u32,
    restored_program_status_register_bits: u32,
    restored_general_register_values: [u32; 13],
) {
    const OWNER_ROM_SHARED_LOOP_CALLBACK_SAVED_CONTEXT_GATE_OPEN_BYTE: u8 = 0x01;

    seed_owner_rom_shared_loop_callback_surface(
        machine,
        callback_pointer,
        alternate_stack_pointer,
        OWNER_ROM_SHARED_LOOP_CALLBACK_SAVED_CONTEXT_GATE_OPEN_BYTE,
    );
    write_word(
        machine,
        OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS,
        restored_context_return_address,
    );
    for (general_register_index, general_register_value) in restored_general_register_values.into_iter().enumerate() {
        write_word(
            machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_CONTEXT_BASE_ADDRESS + (general_register_index as u32 * 4),
            general_register_value,
        );
    }
    write_word(
        machine,
        OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_PROGRAM_STATUS_REGISTER_WORD_ADDRESS,
        restored_program_status_register_bits,
    );
}

pub(super) fn stage_owner_rom_startup_entry_callback_return_surface(machine: &mut GbaMachine) {
    const OWNER_ROM_SHARED_LOOP_CALLBACK_COUNTER_VALUE: u32 = 0x0000_0096;
    const OWNER_ROM_BLANK_SAVE_RETURN_HELPER_POINTER: u32 = 0x0801_8B75;

    seed_owner_rom_startup_entry_shared_loop_carryover_surface(machine);
    seed_owner_rom_startup_entry_callback_return_restore_surface(machine);
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(0, OWNER_ROM_SHARED_LOOP_CALLBACK_COUNTER_VALUE)?;
            register_file.write_register(1, 0x0000_0000)?;
            register_file.write_register(2, 0x0000_0000)?;
            register_file.write_register(3, OWNER_ROM_BLANK_SAVE_RETURN_HELPER_POINTER)?;
            register_file.write_register(8, OWNER_ROM_BLANK_SAVE_RETURN_HELPER_POINTER)?;
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS | 1)
        })
        .unwrap();
}

pub(super) fn stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(machine: &mut GbaMachine) {
    stage_owner_rom_startup_entry_callback_return_surface(machine);
    machine.execute_next_arm7tdmi_instruction().unwrap();
    machine.execute_next_arm7tdmi_instruction().unwrap();
    machine.execute_next_arm7tdmi_instruction().unwrap();
    stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(machine);
    machine.arm7tdmi_sequential_fetch_queue.clear();
    machine.arm7tdmi_next_instruction_fetch_is_sequential = false;
}

pub(super) fn stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(machine: &mut GbaMachine) {
    const OWNER_ROM_STARTUP_ENTRY_REENTRY_FALLTHROUGH_ADDRESS: u32 = 0x0801_7E28;
    const OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER: u32 = OWNER_ROM_STARTUP_STACK_POINTER - 0x20;
    const OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_FIRST_WORD_STARTUP_VALUE: u32 = 0x0000_0200;

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER)?;
            register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, OWNER_ROM_STARTUP_ENTRY_REENTRY_FALLTHROUGH_ADDRESS + 4)
        })
        .unwrap();
    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x04,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1,
    );
    write_word(
        machine,
        OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS,
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS,
    );
    write_word(
        machine,
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS,
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_FIRST_WORD_STARTUP_VALUE,
    );
    write_halfword(machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4, 0x0000);
    write_halfword(machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6, 0x0000);
    seed_owner_rom_shared_startup_loop_entry_waitstate_surface(machine);
}

pub(super) fn restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface(machine: &mut GbaMachine) {
    machine.arm7tdmi_sequential_fetch_queue.clear();
    machine.arm7tdmi_game_pak_prefetch_state = None;
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;
}

pub(super) fn align_owner_rom_startup_entry_second_iteration_reentry_link_register(machine: &mut GbaMachine) {
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(ARM_LINK_REGISTER_INDEX, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS | 1)
        })
        .unwrap();
}

fn seed_owner_rom_startup_entry_shared_loop_carryover_surface(machine: &mut GbaMachine) {
    const OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER: u32 = OWNER_ROM_STARTUP_STACK_POINTER - 0x20;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(4, OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS)?;
            register_file.write_register(5, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET)?;
            register_file.write_register(6, OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS)?;
            register_file.write_register(7, 0x0000_0004)?;
            register_file.write_register(12, 0x0000_0000)?;
            register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER)
        })
        .unwrap();

    write_word(machine, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER, 0x0000_0000);
}

fn seed_owner_rom_startup_entry_callback_return_restore_surface(machine: &mut GbaMachine) {
    const OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER: u32 = OWNER_ROM_STARTUP_STACK_POINTER - 0x20;
    const OWNER_ROM_BLANK_SAVE_RETURN_HELPER_POINTER: u32 = 0x0801_8B75;
    const OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET: u32 = OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS - OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS;

    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x20,
        OWNER_ROM_BLANK_SAVE_RETURN_HELPER_POINTER,
    );
    write_word(machine, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x1C, 0x0000_0000);
    write_word(machine, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x18, 0x0000_0000);
    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x14,
        OWNER_ROM_NON_MODE_TWO_STARTUP_DESCRIPTOR_ADDRESS,
    );
    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x10,
        OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_OFFSET,
    );
    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x0C,
        OWNER_ROM_RUNTIME_TABLE_BASE_ADDRESS,
    );
    write_word(machine, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x08, 0x0000_0004);
    write_word(
        machine,
        OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER - 0x04,
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1,
    );
    write_word(machine, OWNER_ROM_STARTUP_ENTRY_SHARED_LOOP_STACK_POINTER, 0x0000_0000);
}
