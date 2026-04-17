use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX};
use emulation_gba_io::{GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::super::super::super::{arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState, arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState};
use super::super::super::machine_test_support::{GBA_IO_START_ADDRESS, assert_no_pending_dma, read_halfword, read_io_halfword, read_word, write_halfword};
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, OWNER_ROM_IO_IF_HALFWORD_ADDRESS,
    OWNER_ROM_IO_IME_HALFWORD_ADDRESS, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS,
    OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::super::owner_rom_startup_loop_test_support::{
    align_owner_rom_startup_entry_second_iteration_reentry_link_register, build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers,
    restage_owner_rom_startup_entry_current_loop_front_fetch_surface, restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface,
    stage_owner_rom_startup_entry_current_loop_front_reentry_surface, stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface,
    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface,
};
use super::super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address;
use super::{GbaMachine, build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes};

fn seed_owner_rom_stop_request_state(machine: &mut GbaMachine) {
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0x70)
        .unwrap();
    write_halfword(machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0000);
    write_halfword(machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, 0xABCD);
    write_halfword(machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, 0x1111);
    write_halfword(machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, 0x2222);
    write_halfword(machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, 0x0000);
}

fn read_arm7tdmi_general_register_values(machine: &GbaMachine) -> [u32; 16] {
    let mut general_register_values = [0; 16];
    for register_index in 0..16usize {
        general_register_values[register_index] = machine
            .arm7tdmi_register_file()
            .read_register(register_index)
            .unwrap();
    }

    general_register_values
}

#[test]
fn owner_rom_startup_entry_second_iteration_reentry_fallthrough_surface_preserves_seeded_stop_request_state_before_loop_front_resumes() {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();
    let mut staged_loop_front_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, true);

    let reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_iteration_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    seed_owner_rom_stop_request_state(&mut full_startup_entry_machine);
    seed_owner_rom_stop_request_state(&mut staged_loop_front_machine);

    let reached_reentry_fallthrough =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_reentry_fallthrough);

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut staged_loop_front_machine);

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(
        staged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    for register_index in 0..16usize {
        if register_index == ARM_LINK_REGISTER_INDEX {
            continue;
        }
        assert_eq!(
            full_startup_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            staged_loop_front_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            "register r{register_index} diverged at the seeded stop-request reentry fallthrough"
        );
    }
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS | 1
    );
    assert_eq!(
        staged_loop_front_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS | 1
    );

    let full_stack_pointer = full_startup_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let staged_stack_pointer = staged_loop_front_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    for stack_slot_offset in [
        -0x20i32, -0x1C, -0x18, -0x14, -0x10, -0x0C, -0x08, -0x04, 0x00, 0x04, 0x08, 0x0C, 0x10, 0x14,
    ] {
        let full_stack_slot_address = full_stack_pointer.wrapping_add_signed(stack_slot_offset);
        let staged_stack_slot_address = staged_stack_pointer.wrapping_add_signed(stack_slot_offset);
        assert_eq!(
            read_word(&full_startup_entry_machine, full_stack_slot_address),
            read_word(&staged_loop_front_machine, staged_stack_slot_address),
            "stack slot {stack_slot_offset:+#06X} diverged at the seeded stop-request reentry fallthrough"
        );
    }

    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS),
        read_halfword(&staged_loop_front_machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        read_halfword(&staged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
        read_halfword(&staged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
        read_halfword(&staged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
        read_halfword(&staged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS)
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        staged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap()
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        read_word(&staged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS)
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        staged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap()
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_second_iteration_with_real_flag_service_bytes_still_returns_without_entering_the_stop_path_from_the_current_reentry_surface() {
    let mut machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();

    let reached_first_iteration_return = step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    seed_owner_rom_stop_request_state(&mut machine);

    let reached_second_iteration_return =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_second_iteration_return);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(read_halfword(&machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS), 0xABCD);
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        0x70
    );
    assert_eq!(read_word(&machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert!(
        !machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "Stop")
    );
    assert!(
        !machine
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
fn owner_rom_startup_entry_seeded_stop_request_reentry_matches_a_staged_loop_front_machine_through_the_next_callback_return_suffix_once_the_link_register_is_aligned()
 {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();
    let mut staged_loop_front_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, true);

    let reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_iteration_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    seed_owner_rom_stop_request_state(&mut full_startup_entry_machine);
    seed_owner_rom_stop_request_state(&mut staged_loop_front_machine);

    let reached_reentry_fallthrough =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_reentry_fallthrough);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut staged_loop_front_machine);
    align_owner_rom_startup_entry_second_iteration_reentry_link_register(&mut staged_loop_front_machine);

    let full_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let staged_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut staged_loop_front_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(full_reached_callback_return_suffix);
    assert!(staged_reached_callback_return_suffix);

    for expected_instruction_address in [
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS + 2,
        OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS,
    ] {
        assert_eq!(
            full_startup_entry_machine
                .runtime_state()
                .unwrap()
                .current_instruction_address(),
            Some(expected_instruction_address)
        );
        assert_eq!(
            staged_loop_front_machine
                .runtime_state()
                .unwrap()
                .current_instruction_address(),
            Some(expected_instruction_address)
        );

        for register_index in 0..16usize {
            assert_eq!(
                full_startup_entry_machine
                    .arm7tdmi_register_file()
                    .read_register(register_index)
                    .unwrap(),
                staged_loop_front_machine
                    .arm7tdmi_register_file()
                    .read_register(register_index)
                    .unwrap(),
                "register r{register_index} diverged after seeded stop-request reentry alignment"
            );
        }
        assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
        assert_eq!(staged_loop_front_machine.arm7tdmi_low_power_state, None);
        assert_eq!(
            full_startup_entry_machine
                .memory_map
                .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
                .unwrap(),
            staged_loop_front_machine
                .memory_map
                .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
                .unwrap()
        );
        assert_eq!(
            read_halfword(&full_startup_entry_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
            read_halfword(&staged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS)
        );
        assert_eq!(
            read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
            read_halfword(&staged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS)
        );
        assert_eq!(
            read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
            read_halfword(&staged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS)
        );
        assert_eq!(
            read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
            read_halfword(&staged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS)
        );

        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        staged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(
        staged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS + 2)
    );
    assert_eq!(
        full_startup_entry_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS | 1
    );
    assert_eq!(
        staged_loop_front_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS | 1
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        0x70
    );
    assert_eq!(
        staged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        0x70
    );
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_eq!(read_word(&staged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0000);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_still_misses_the_real_stop_boundary_even_though_the_restaged_reentry_surface_reaches_it() {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();
    let mut staged_loop_front_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, true);

    let reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_iteration_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    seed_owner_rom_stop_request_state(&mut full_startup_entry_machine);
    seed_owner_rom_stop_request_state(&mut staged_loop_front_machine);

    let reached_reentry_fallthrough =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_reentry_fallthrough);

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut staged_loop_front_machine);
    align_owner_rom_startup_entry_second_iteration_reentry_link_register(&mut staged_loop_front_machine);

    let full_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let staged_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut staged_loop_front_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(full_reached_callback_return_suffix);
    assert!(staged_reached_callback_return_suffix);

    for _suffix_instruction_index in 0..3usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        staged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(
        staged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS + 2)
    );

    stage_owner_rom_startup_entry_current_loop_front_reentry_surface(&mut staged_loop_front_machine);

    assert_eq!(
        staged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    for register_index in 0..16usize {
        assert_eq!(
            full_startup_entry_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            staged_loop_front_machine
                .arm7tdmi_register_file()
                .read_register(register_index)
                .unwrap(),
            "register r{register_index} diverged after the repeated loop-front handoff restage"
        );
    }

    let full_stack_pointer = full_startup_entry_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();
    let staged_stack_pointer = staged_loop_front_machine
        .arm7tdmi_register_file()
        .read_register(ARM_STACK_POINTER_REGISTER_INDEX)
        .unwrap();

    for stack_slot_offset in [
        -0x20i32, -0x1C, -0x18, -0x14, -0x10, -0x0C, -0x08, -0x04, 0x00, 0x04, 0x08, 0x0C, 0x10, 0x14,
    ] {
        let full_stack_slot_address = full_stack_pointer.wrapping_add_signed(stack_slot_offset);
        let staged_stack_slot_address = staged_stack_pointer.wrapping_add_signed(stack_slot_offset);
        assert_eq!(
            read_word(&full_startup_entry_machine, full_stack_slot_address),
            read_word(&staged_loop_front_machine, staged_stack_slot_address),
            "stack slot {stack_slot_offset:+#06X} diverged after the repeated loop-front handoff restage"
        );
    }

    let full_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);
    let staged_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut staged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);

    assert!(!full_reached_stop_boundary);
    assert!(staged_reached_stop_boundary);
    assert_ne!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(
        staged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(
        staged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        0x30
    );
    assert_eq!(
        read_halfword(&staged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        0x0080
    );
    assert_eq!(read_halfword(&staged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS), 0x8304);
    assert_eq!(read_halfword(&staged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS), 0x3000);
    assert_eq!(read_halfword(&staged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(staged_loop_front_machine.arm7tdmi_low_power_state, None);
    assert!(
        staged_loop_front_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    let staged_stop_instruction_step = staged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        staged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
    );
    assert_eq!(staged_loop_front_machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert!(matches!(
        staged_stop_instruction_step.execution_outcome(),
        crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(
            crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt::Stop
        )
    ));
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .all(|entry| entry.software_interrupt_summary() != "Stop")
    );
    assert!(
        staged_loop_front_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| { entry.instruction_address() == OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS && entry.software_interrupt_summary() == "Stop" })
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_reentry_surface_still_reaches_the_real_flag_service_stop_boundary_once_the_loop_front_handoff_is_restaged() {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, true);

    seed_owner_rom_stop_request_state(&mut machine);
    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut machine);
    align_owner_rom_startup_entry_second_iteration_reentry_link_register(&mut machine);

    let reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(reached_flag_service_stop_boundary);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        0x30
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS), 0x0080);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS), 0x8304);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS), 0x3000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert!(
        machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );

    let stop_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
    );
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert!(matches!(
        stop_instruction_step.execution_outcome(),
        crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(
            crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt::Stop
        )
    ));
    assert!(
        machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| { entry.instruction_address() == OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS && entry.software_interrupt_summary() == "Stop" })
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
fn owner_rom_startup_entry_seeded_stop_request_still_misses_the_real_stop_boundary_after_a_fetch_surface_only_restage() {
    let mut baseline_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();
    let mut fetch_surface_restaged_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();

    for machine in [&mut baseline_machine, &mut fetch_surface_restaged_machine] {
        let reached_first_iteration_return = step_machine_until_current_instruction_address(machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

        assert!(reached_first_iteration_return);
        assert_eq!(
            machine.runtime_state().unwrap().current_instruction_address(),
            Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
        );

        machine.execute_next_arm7tdmi_instruction().unwrap();

        assert_eq!(
            machine.runtime_state().unwrap().current_instruction_address(),
            Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
        );

        seed_owner_rom_stop_request_state(machine);

        let reached_reentry_fallthrough = step_machine_until_current_instruction_address(machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);
        let reached_callback_return_suffix =
            step_machine_until_current_instruction_address(machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);

        assert!(reached_reentry_fallthrough);
        assert!(reached_callback_return_suffix);

        for _suffix_instruction_index in 0..3usize {
            machine.execute_next_arm7tdmi_instruction().unwrap();
        }

        assert_eq!(
            machine.runtime_state().unwrap().current_instruction_address(),
            Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
        );
    }

    assert_eq!(
        read_arm7tdmi_general_register_values(&baseline_machine),
        read_arm7tdmi_general_register_values(&fetch_surface_restaged_machine)
    );
    assert_eq!(
        baseline_machine.arm7tdmi_low_power_state,
        fetch_surface_restaged_machine.arm7tdmi_low_power_state
    );
    assert_eq!(
        baseline_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        fetch_surface_restaged_machine.arm7tdmi_irq_entry_delay_remaining_cycles
    );
    assert_eq!(
        read_halfword(&baseline_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        read_halfword(&fetch_surface_restaged_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&baseline_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
        read_halfword(&fetch_surface_restaged_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&baseline_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
        read_halfword(&fetch_surface_restaged_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&baseline_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS),
        read_halfword(&fetch_surface_restaged_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&baseline_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
        read_halfword(&fetch_surface_restaged_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS)
    );
    assert_eq!(
        baseline_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        fetch_surface_restaged_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap()
    );
    assert_eq!(
        read_word(&baseline_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        read_word(&fetch_surface_restaged_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS)
    );
    assert_eq!(
        baseline_machine.arm7tdmi_game_pak_prefetch_state,
        fetch_surface_restaged_machine.arm7tdmi_game_pak_prefetch_state
    );
    assert_eq!(
        baseline_machine.active_game_pak_irq_entry_delay_cycles,
        fetch_surface_restaged_machine.active_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        baseline_machine.pending_game_pak_irq_entry_delay_cycles,
        fetch_surface_restaged_machine.pending_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        baseline_machine.arm7tdmi_sequential_fetch_queue,
        fetch_surface_restaged_machine.arm7tdmi_sequential_fetch_queue
    );
    assert_eq!(
        baseline_machine.arm7tdmi_next_instruction_fetch_is_sequential,
        fetch_surface_restaged_machine.arm7tdmi_next_instruction_fetch_is_sequential
    );

    restage_owner_rom_startup_entry_current_loop_front_fetch_surface(&mut fetch_surface_restaged_machine);

    assert_eq!(
        fetch_surface_restaged_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(
        fetch_surface_restaged_machine.arm7tdmi_game_pak_prefetch_state,
        baseline_machine.arm7tdmi_game_pak_prefetch_state
    );
    assert_eq!(
        fetch_surface_restaged_machine.active_game_pak_irq_entry_delay_cycles,
        baseline_machine.active_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        fetch_surface_restaged_machine.pending_game_pak_irq_entry_delay_cycles,
        baseline_machine.pending_game_pak_irq_entry_delay_cycles
    );

    let baseline_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut baseline_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);
    let restaged_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut fetch_surface_restaged_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);

    assert!(!baseline_reached_stop_boundary);
    assert!(!restaged_reached_stop_boundary);
    assert_ne!(
        baseline_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_ne!(
        fetch_surface_restaged_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(baseline_machine.arm7tdmi_low_power_state, None);
    assert_eq!(fetch_surface_restaged_machine.arm7tdmi_low_power_state, None);
    assert!(
        baseline_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .all(|entry| entry.software_interrupt_summary() != "Stop")
    );
    assert!(
        fetch_surface_restaged_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .all(|entry| entry.software_interrupt_summary() != "Stop")
    );
    assert_no_pending_dma(&baseline_machine);
    assert_no_pending_dma(&fetch_surface_restaged_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_live_fetch_surface_restage_still_reaches_the_real_stop_boundary() {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();
    let mut restaged_loop_front_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, true);

    let reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_iteration_return);
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );

    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    seed_owner_rom_stop_request_state(&mut full_startup_entry_machine);
    seed_owner_rom_stop_request_state(&mut restaged_loop_front_machine);

    let reached_reentry_fallthrough =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_reentry_fallthrough);

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut restaged_loop_front_machine);
    align_owner_rom_startup_entry_second_iteration_reentry_link_register(&mut restaged_loop_front_machine);

    let full_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let restaged_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(full_reached_callback_return_suffix);
    assert!(restaged_reached_callback_return_suffix);

    for _suffix_instruction_index in 0..3usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(&mut restaged_loop_front_machine);
    restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface(&mut restaged_loop_front_machine);

    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap()
    );
    assert_eq!(
        read_arm7tdmi_general_register_values(&full_startup_entry_machine),
        read_arm7tdmi_general_register_values(&restaged_loop_front_machine)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_low_power_state,
        restaged_loop_front_machine.arm7tdmi_low_power_state
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
        restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state
    );
    assert_eq!(
        full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_sequential_fetch_queue,
        restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential,
        restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential
    );
    assert!(full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential);

    let full_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);
    let restaged_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);

    assert!(!full_reached_stop_boundary);
    assert!(restaged_reached_stop_boundary);
    assert_ne!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(
        restaged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(restaged_loop_front_machine.arm7tdmi_low_power_state, None);
    assert_eq!(
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        0x30
    );
    assert_eq!(
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        0x0080
    );
    assert_eq!(read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS), 0x8304);
    assert_eq!(read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS), 0x3000);
    assert_eq!(read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .all(|entry| entry.software_interrupt_summary() != "Stop")
    );
    assert!(
        restaged_loop_front_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_live_fetch_surface_alignment_diverges_four_instructions_later_only_in_game_pak_prefetch_credit() {
    const OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS: u32 = 0x0801_9A66;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();
    let mut restaged_loop_front_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, true);

    let reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_iteration_return);
    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    seed_owner_rom_stop_request_state(&mut full_startup_entry_machine);
    seed_owner_rom_stop_request_state(&mut restaged_loop_front_machine);

    let reached_reentry_fallthrough =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_reentry_fallthrough);

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut restaged_loop_front_machine);
    align_owner_rom_startup_entry_second_iteration_reentry_link_register(&mut restaged_loop_front_machine);

    let full_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let restaged_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(full_reached_callback_return_suffix);
    assert!(restaged_reached_callback_return_suffix);

    for _suffix_instruction_index in 0..3usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(&mut restaged_loop_front_machine);
    restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface(&mut restaged_loop_front_machine);

    for _instruction_index in 0..4usize {
        assert_eq!(
            full_startup_entry_machine.runtime_state().unwrap(),
            restaged_loop_front_machine.runtime_state().unwrap()
        );
        assert_eq!(
            read_arm7tdmi_general_register_values(&full_startup_entry_machine),
            read_arm7tdmi_general_register_values(&restaged_loop_front_machine)
        );
        assert_eq!(
            full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
            restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles
        );
        assert_eq!(
            full_startup_entry_machine.arm7tdmi_low_power_state,
            restaged_loop_front_machine.arm7tdmi_low_power_state
        );
        assert_eq!(
            full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
            restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state
        );
        assert_eq!(
            full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles,
            restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles
        );
        assert_eq!(
            full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles,
            restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles
        );
        assert_eq!(
            full_startup_entry_machine.arm7tdmi_sequential_fetch_queue,
            restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue
        );
        assert_eq!(
            full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential,
            restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential
        );
        assert_eq!(
            read_halfword(&full_startup_entry_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
            read_halfword(&restaged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS)
        );
        assert_eq!(
            read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
            read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS)
        );
        assert_eq!(
            read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
            read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS)
        );
        assert_eq!(
            read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS),
            read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS)
        );
        assert_eq!(
            read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
            read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS)
        );
        assert_eq!(
            full_startup_entry_machine
                .memory_map
                .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
                .unwrap(),
            restaged_loop_front_machine
                .memory_map
                .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
                .unwrap()
        );
        assert_eq!(
            read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
            read_word(&restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS)
        );

        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS)
    );
    assert_eq!(
        restaged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS)
    );
    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap()
    );
    assert_eq!(
        read_arm7tdmi_general_register_values(&full_startup_entry_machine),
        read_arm7tdmi_general_register_values(&restaged_loop_front_machine)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_low_power_state,
        restaged_loop_front_machine.arm7tdmi_low_power_state
    );
    assert_eq!(
        full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_sequential_fetch_queue,
        restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential,
        restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS)
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap()
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        read_word(&restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(
            OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS,
            4,
        ))
    );
    assert_eq!(restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state, None);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_recreated_game_pak_prefetch_credit_alone_still_reaches_the_real_stop_boundary() {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();
    let mut restaged_loop_front_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, true);

    let reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_iteration_return);
    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    seed_owner_rom_stop_request_state(&mut full_startup_entry_machine);
    seed_owner_rom_stop_request_state(&mut restaged_loop_front_machine);

    let reached_reentry_fallthrough =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_reentry_fallthrough);

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut restaged_loop_front_machine);
    align_owner_rom_startup_entry_second_iteration_reentry_link_register(&mut restaged_loop_front_machine);

    let full_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let restaged_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(full_reached_callback_return_suffix);
    assert!(restaged_reached_callback_return_suffix);

    for _suffix_instruction_index in 0..3usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(&mut restaged_loop_front_machine);
    restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface(&mut restaged_loop_front_machine);

    for _instruction_index in 0..4usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    assert!(
        full_startup_entry_machine
            .arm7tdmi_game_pak_prefetch_state
            .is_some()
    );
    assert_eq!(restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state, None);

    restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state = full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state;

    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap()
    );
    assert_eq!(
        read_arm7tdmi_general_register_values(&full_startup_entry_machine),
        read_arm7tdmi_general_register_values(&restaged_loop_front_machine)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_low_power_state,
        restaged_loop_front_machine.arm7tdmi_low_power_state
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
        restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state
    );
    assert_eq!(
        full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_sequential_fetch_queue,
        restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential,
        restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS)
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
        read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS)
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap()
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        read_word(&restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS)
    );

    let full_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);
    let restaged_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);

    assert!(!full_reached_stop_boundary);
    assert!(restaged_reached_stop_boundary);
    assert_ne!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(
        restaged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(restaged_loop_front_machine.arm7tdmi_low_power_state, None);
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .all(|entry| entry.software_interrupt_summary() != "Stop")
    );
    assert!(
        restaged_loop_front_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .all(|entry| entry.software_interrupt_summary() != "Stop")
    );
    assert!(
        restaged_loop_front_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_prefetch_credit_recreation_diverges_immediately_when_waitstate_control_is_not_mirrored() {
    const OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS: u32 = 0x0801_9A66;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();
    let mut restaged_loop_front_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, true);

    let reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_iteration_return);
    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    seed_owner_rom_stop_request_state(&mut full_startup_entry_machine);
    seed_owner_rom_stop_request_state(&mut restaged_loop_front_machine);

    let reached_reentry_fallthrough =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_reentry_fallthrough);

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut restaged_loop_front_machine);
    align_owner_rom_startup_entry_second_iteration_reentry_link_register(&mut restaged_loop_front_machine);

    let full_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let restaged_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(full_reached_callback_return_suffix);
    assert!(restaged_reached_callback_return_suffix);

    for _suffix_instruction_index in 0..3usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(&mut restaged_loop_front_machine);
    restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface(&mut restaged_loop_front_machine);

    for _instruction_index in 0..4usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state = full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state;

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS)
    );
    assert_eq!(
        restaged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS)
    );
    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap()
    );
    assert_eq!(
        read_arm7tdmi_general_register_values(&full_startup_entry_machine),
        read_arm7tdmi_general_register_values(&restaged_loop_front_machine)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_low_power_state,
        restaged_loop_front_machine.arm7tdmi_low_power_state
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
        restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state
    );
    assert_eq!(
        full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_sequential_fetch_queue,
        restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential,
        restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET), 0x0020);
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET), 0x0D00);
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);
    assert_eq!(read_io_halfword(&restaged_loop_front_machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0000);

    let full_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(
        full_instruction_step.instruction_address(),
        OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS
    );
    assert_eq!(
        restaged_instruction_step.instruction_address(),
        OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS
    );
    assert_eq!(full_instruction_step.opcode_bits(), restaged_instruction_step.opcode_bits());
    assert_eq!(full_instruction_step.execution_outcome(), restaged_instruction_step.execution_outcome());
    assert_eq!(full_instruction_step.cycle_count(), 1);
    assert_eq!(restaged_instruction_step.cycle_count(), 3);
    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap()
    );
    assert_eq!(
        read_arm7tdmi_general_register_values(&full_startup_entry_machine),
        read_arm7tdmi_general_register_values(&restaged_loop_front_machine)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_low_power_state,
        restaged_loop_front_machine.arm7tdmi_low_power_state
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(
            OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS + 2,
            3,
        ))
    );
    assert_eq!(restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state, None);
    assert_eq!(
        full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_sequential_fetch_queue,
        restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential,
        restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential
    );
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_prefetch_credit_and_waitstate_control_recreation_match_the_next_instruction_timing() {
    const OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS: u32 = 0x0801_9A66;

    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();
    let mut restaged_loop_front_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, true);

    let reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_iteration_return);
    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    seed_owner_rom_stop_request_state(&mut full_startup_entry_machine);
    seed_owner_rom_stop_request_state(&mut restaged_loop_front_machine);

    let reached_reentry_fallthrough =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_reentry_fallthrough);

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut restaged_loop_front_machine);
    align_owner_rom_startup_entry_second_iteration_reentry_link_register(&mut restaged_loop_front_machine);

    let full_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let restaged_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(full_reached_callback_return_suffix);
    assert!(restaged_reached_callback_return_suffix);

    for _suffix_instruction_index in 0..3usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(&mut restaged_loop_front_machine);
    restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface(&mut restaged_loop_front_machine);

    for _instruction_index in 0..4usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state = full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state;

    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS)
    );
    assert_eq!(read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4014);
    assert_eq!(read_io_halfword(&restaged_loop_front_machine, GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0000);

    write_halfword(
        &mut restaged_loop_front_machine,
        GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
    );

    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_REGISTER_WAITCNT_OFFSET)
    );
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET)
    );
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET)
    );

    let full_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_instruction_step, restaged_instruction_step);
    assert_eq!(
        full_instruction_step.instruction_address(),
        OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS
    );
    assert_eq!(full_instruction_step.cycle_count(), 1);
    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap()
    );
    assert_eq!(
        read_arm7tdmi_general_register_values(&full_startup_entry_machine),
        read_arm7tdmi_general_register_values(&restaged_loop_front_machine)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_low_power_state,
        restaged_loop_front_machine.arm7tdmi_low_power_state
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
        restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(
            OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS + 2,
            3,
        ))
    );
    assert_eq!(
        full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles,
        restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_sequential_fetch_queue,
        restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential,
        restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential
    );
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_prefetch_credit_and_waitcnt_recreation_still_reaches_the_real_stop_boundary() {
    let mut full_startup_entry_machine = build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes();
    let mut restaged_loop_front_machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, true);

    let reached_first_iteration_return =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_first_iteration_return);
    full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    seed_owner_rom_stop_request_state(&mut full_startup_entry_machine);
    seed_owner_rom_stop_request_state(&mut restaged_loop_front_machine);

    let reached_reentry_fallthrough =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, 524_288);

    assert!(reached_reentry_fallthrough);

    stage_owner_rom_startup_entry_second_iteration_loop_front_reentry_surface(&mut restaged_loop_front_machine);
    align_owner_rom_startup_entry_second_iteration_reentry_link_register(&mut restaged_loop_front_machine);

    let full_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 524_288);
    let restaged_reached_callback_return_suffix =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, 262_144);

    assert!(full_reached_callback_return_suffix);
    assert!(restaged_reached_callback_return_suffix);

    for _suffix_instruction_index in 0..3usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    stage_owner_rom_startup_entry_current_loop_front_register_and_stack_reentry_surface(&mut restaged_loop_front_machine);
    restage_owner_rom_startup_entry_current_loop_front_live_fetch_surface(&mut restaged_loop_front_machine);

    for _instruction_index in 0..4usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state = full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state;
    write_halfword(
        &mut restaged_loop_front_machine,
        0x0400_0000 + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
    );

    let full_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);
    let restaged_reached_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 16_384);

    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_REGISTER_WAITCNT_OFFSET)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
        restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state
    );
    assert!(!full_reached_stop_boundary);
    assert!(restaged_reached_stop_boundary);
    assert_ne!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(
        restaged_loop_front_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(restaged_loop_front_machine.arm7tdmi_low_power_state, None);
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .all(|entry| entry.software_interrupt_summary() != "Stop")
    );
    assert!(
        restaged_loop_front_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .all(|entry| entry.software_interrupt_summary() != "Stop")
    );
    assert!(
        restaged_loop_front_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}
