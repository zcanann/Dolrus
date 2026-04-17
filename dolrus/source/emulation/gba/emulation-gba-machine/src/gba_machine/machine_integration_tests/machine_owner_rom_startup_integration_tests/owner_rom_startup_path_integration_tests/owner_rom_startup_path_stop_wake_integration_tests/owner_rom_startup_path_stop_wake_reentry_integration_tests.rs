use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX};

use super::super::super::super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_word};
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, OWNER_ROM_IO_IME_HALFWORD_ADDRESS,
    OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_PREPARE_RETURN_ADDRESS,
    OWNER_ROM_SIXTH_HARDWARE_SETUP_INIT_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address;
use super::build_initialized_owner_rom_startup_entry_machine_with_real_shared_loop_helpers_and_real_flag_service_bytes;
use super::owner_rom_startup_path_stop_wake_resume_test_support::assert_seeded_stop_request_machine_non_register_surfaces_match;
use super::owner_rom_startup_path_stop_wake_test_support::{
    align_seeded_stop_request_second_iteration_reentry_surface, build_seeded_stop_request_second_iteration_reentry_machines, seed_owner_rom_stop_request_state,
    step_seeded_stop_request_machines_to_callback_return_suffix_boundary,
};

fn assert_seeded_stop_request_reentry_non_register_surfaces_match(
    full_startup_entry_machine: &super::GbaMachine,
    staged_loop_front_machine: &super::GbaMachine,
    comparison_context: &str,
) {
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_low_power_state, staged_loop_front_machine.arm7tdmi_low_power_state,
        "low-power state diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, staged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        "IRQ entry delay diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        read_halfword(staged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        "flag-service backup diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
        read_halfword(staged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
        "KEYCNT diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
        read_halfword(staged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
        "IE diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
        read_halfword(staged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
        "IME diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS),
        read_halfword(staged_loop_front_machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS),
        "SOUNDBIAS diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        staged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        "runtime hardware flag diverged {comparison_context}"
    );
    assert_eq!(
        read_word(full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        read_word(staged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        "runtime loop counter diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        staged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        "startup status flag diverged {comparison_context}"
    );
}

fn assert_seeded_stop_request_reentry_aligned_machine_surfaces_match(
    full_startup_entry_machine: &super::GbaMachine,
    staged_loop_front_machine: &super::GbaMachine,
    comparison_context: &str,
) {
    assert_seeded_stop_request_machine_non_register_surfaces_match(full_startup_entry_machine, staged_loop_front_machine, comparison_context);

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
            "register r{register_index} diverged {comparison_context}"
        );
    }
}

#[test]
fn owner_rom_startup_entry_second_iteration_reentry_fallthrough_surface_preserves_seeded_stop_request_state_before_loop_front_resumes() {
    let (full_startup_entry_machine, staged_loop_front_machine) = build_seeded_stop_request_second_iteration_reentry_machines();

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

    assert_seeded_stop_request_reentry_non_register_surfaces_match(
        &full_startup_entry_machine,
        &staged_loop_front_machine,
        "at the seeded stop-request reentry fallthrough",
    );
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS), 0x0200);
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
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS), 0x0200);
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
    let (mut full_startup_entry_machine, mut staged_loop_front_machine) = build_seeded_stop_request_second_iteration_reentry_machines();

    align_seeded_stop_request_second_iteration_reentry_surface(&mut staged_loop_front_machine);
    step_seeded_stop_request_machines_to_callback_return_suffix_boundary(&mut full_startup_entry_machine, &mut staged_loop_front_machine);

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

        assert_seeded_stop_request_reentry_aligned_machine_surfaces_match(
            &full_startup_entry_machine,
            &staged_loop_front_machine,
            "after seeded stop-request reentry alignment",
        );
        assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS), 0x0200);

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
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS), 0x0200);
    assert_eq!(read_halfword(&staged_loop_front_machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS), 0x0200);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&staged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_reentry_surface_still_reaches_the_real_flag_service_stop_boundary_once_the_loop_front_handoff_is_restaged() {
    let (_, mut machine) = build_seeded_stop_request_second_iteration_reentry_machines();

    align_seeded_stop_request_second_iteration_reentry_surface(&mut machine);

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
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS), 0x0000);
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
