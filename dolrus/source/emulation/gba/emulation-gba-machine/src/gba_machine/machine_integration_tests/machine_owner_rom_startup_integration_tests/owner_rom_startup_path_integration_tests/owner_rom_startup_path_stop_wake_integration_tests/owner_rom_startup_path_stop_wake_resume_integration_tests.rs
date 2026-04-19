use emulation_gba_interrupts::GbaInterruptKind;

use super::super::super::super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_word, write_halfword};
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_IO_IE_HALFWORD_ADDRESS, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS,
    OWNER_ROM_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_HALFWORD_ADDRESS, OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS,
    OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TAIL_MODE_TWO_CARRYOVER_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS, OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::super::owner_rom_startup_machine_state_support::{
    stage_owner_rom_no_bios_irq_handler_callback_thunk, step_machine_until_current_instruction_address,
    step_machine_until_current_instruction_address_with_machine_steps,
};
use super::owner_rom_startup_path_stop_wake_resume_test_support::{
    assert_seeded_stop_request_machine_surfaces_match, assert_seeded_stop_request_machine_visible_register_surfaces_match,
    build_loaded_program_entry_seeded_stop_request_restaged_exact_state_loop_front_handoff_machines,
    build_loaded_program_entry_seeded_stop_request_restaged_loop_front_handoff_machines, build_seeded_stop_request_restaged_loop_front_handoff_machines,
};
use crate::GbaMachine;

fn assert_owner_rom_no_bios_irq_handler_window_is_blank(machine: &GbaMachine) {
    let actual_window_words = (0..8usize)
        .map(|window_word_index| read_word(machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + (window_word_index as u32 * 4)))
        .collect::<Vec<_>>();

    let blank_window_is_cleared = actual_window_words == vec![0x0000_0000; 8];
    let blank_window_is_uninitialized = actual_window_words == vec![0xFFFF_FFFF; 8];

    assert!(
        blank_window_is_cleared || blank_window_is_uninitialized,
        "unexpected no-bios IRQ handler window contents: {actual_window_words:?}"
    );
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_synthetic_no_bios_irq_return_boundary_when_the_iwram_handler_window_remains_blank()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "before entering the blank-window no-bios IRQ resume path",
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&full_startup_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_loop_front_machine);

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the real stop boundary before the blank-window Stop executes",
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&full_startup_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_loop_front_machine);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "after executing Stop before the blank-window wake request",
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&full_startup_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_loop_front_machine);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "after queuing the Game Pak wake request for the blank-window resume path",
    );

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "after the first wake-delay machine step for the blank-window resume path",
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&full_startup_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_loop_front_machine);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the synthetic no-bios IRQ entry boundary with the blank IWRAM handler window",
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_HALFWORD_ADDRESS) & GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask()
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&full_startup_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_loop_front_machine);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );
    let restaged_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );

    assert!(full_reached_flag_service_resume_boundary);
    assert!(restaged_reached_flag_service_resume_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "after the synthetic no-bios IRQ handler returns into owner-rom resume code with the cleared IWRAM handler window",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
    );
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&full_startup_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_loop_front_machine);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_staged_no_bios_irq_return_boundary()
{
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "after staging the no-bios IRQ handler thunk",
    );

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the real stop boundary before Stop executes",
    );

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "after executing the Stop instruction",
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "after queuing the Game Pak wake request",
    );

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "after the first wake-delay machine step",
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the staged no-bios IRQ entry boundary",
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_HALFWORD_ADDRESS) & GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask()
    );

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );
    let restaged_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );

    assert!(full_reached_flag_service_resume_boundary);
    assert!(restaged_reached_flag_service_resume_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "after the staged no-bios IRQ handler returns into owner-ROM resume code",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
    );
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn loaded_program_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_real_second_iteration_machine_through_the_staged_no_bios_irq_return_boundary()
 {
    let (mut loaded_program_entry_machine, mut restaged_real_second_iteration_machine) =
        build_loaded_program_entry_seeded_stop_request_restaged_loop_front_handoff_machines(true);

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after staging the no-bios IRQ handler thunk on the loaded-program stop-wake resume handoff",
    );

    let loaded_program_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut loaded_program_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary = step_machine_until_current_instruction_address(
        &mut restaged_real_second_iteration_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS,
        262_144,
    );

    assert!(loaded_program_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);
    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "at the loaded-program stop boundary before Stop executes",
    );

    let loaded_program_stop_instruction_step = loaded_program_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_real_second_iteration_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(loaded_program_stop_instruction_step, restaged_stop_instruction_step);
    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after executing Stop on the loaded-program resume handoff",
    );
    assert_eq!(
        loaded_program_entry_machine.arm7tdmi_low_power_state,
        Some(GbaMachineArm7tdmiLowPowerState::Stop)
    );

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after queuing the Game Pak wake request on the loaded-program resume handoff",
    );

    let loaded_program_delayed_stop_step_outcome = loaded_program_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_real_second_iteration_machine.step(1).unwrap();

    assert_eq!(loaded_program_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);
    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after the first wake-delay machine step on the loaded-program resume handoff",
    );
    assert_eq!(
        loaded_program_entry_machine.arm7tdmi_low_power_state,
        Some(GbaMachineArm7tdmiLowPowerState::Stop)
    );

    let loaded_program_irq_entry_step_outcome = loaded_program_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_real_second_iteration_machine.step(6).unwrap();

    assert_eq!(loaded_program_irq_entry_step_outcome, restaged_irq_entry_step_outcome);
    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "at the staged no-bios IRQ entry boundary on the loaded-program resume handoff",
    );
    assert_eq!(
        read_halfword(&loaded_program_entry_machine, OWNER_ROM_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_HALFWORD_ADDRESS) & GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask()
    );

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let loaded_program_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut loaded_program_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );
    let restaged_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_real_second_iteration_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );

    assert!(loaded_program_reached_flag_service_resume_boundary);
    assert!(restaged_reached_flag_service_resume_boundary);
    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after the staged no-bios IRQ handler returns into loaded-program owner-ROM resume code",
    );
    assert_eq!(
        loaded_program_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
    );
    assert_eq!(read_halfword(&loaded_program_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_no_pending_dma(&loaded_program_entry_machine);
    assert_no_pending_dma(&restaged_real_second_iteration_machine);
}

#[test]
fn loaded_program_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_real_second_iteration_machine_through_the_synthetic_no_bios_irq_return_boundary_when_the_iwram_handler_window_remains_blank()
 {
    let (mut loaded_program_entry_machine, mut restaged_real_second_iteration_machine) =
        build_loaded_program_entry_seeded_stop_request_restaged_loop_front_handoff_machines(true);

    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "before entering the blank-window loaded-program no-bios IRQ resume path",
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);

    let loaded_program_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut loaded_program_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary = step_machine_until_current_instruction_address(
        &mut restaged_real_second_iteration_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS,
        262_144,
    );

    assert!(loaded_program_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);
    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "at the loaded-program stop boundary before the blank-window Stop executes",
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);

    let loaded_program_stop_instruction_step = loaded_program_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_real_second_iteration_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(loaded_program_stop_instruction_step, restaged_stop_instruction_step);
    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after executing Stop before the blank-window wake request on the loaded-program resume handoff",
    );
    assert_eq!(
        loaded_program_entry_machine.arm7tdmi_low_power_state,
        Some(GbaMachineArm7tdmiLowPowerState::Stop)
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after queuing the Game Pak wake request for the blank-window loaded-program resume path",
    );

    let loaded_program_delayed_stop_step_outcome = loaded_program_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_real_second_iteration_machine.step(1).unwrap();

    assert_eq!(loaded_program_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);
    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after the first wake-delay machine step for the blank-window loaded-program resume path",
    );
    assert_eq!(
        loaded_program_entry_machine.arm7tdmi_low_power_state,
        Some(GbaMachineArm7tdmiLowPowerState::Stop)
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);

    let loaded_program_irq_entry_step_outcome = loaded_program_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_real_second_iteration_machine.step(6).unwrap();

    assert_eq!(loaded_program_irq_entry_step_outcome, restaged_irq_entry_step_outcome);
    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "at the synthetic no-bios IRQ entry boundary with the blank IWRAM handler window on the loaded-program resume handoff",
    );
    assert_eq!(
        read_halfword(&loaded_program_entry_machine, OWNER_ROM_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_HALFWORD_ADDRESS) & GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask()
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let loaded_program_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut loaded_program_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );
    let restaged_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_real_second_iteration_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );

    assert!(loaded_program_reached_flag_service_resume_boundary);
    assert!(restaged_reached_flag_service_resume_boundary);
    assert_seeded_stop_request_machine_visible_register_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after the synthetic no-bios IRQ handler returns into loaded-program owner-ROM resume code with the blank IWRAM handler window",
    );
    assert_eq!(
        loaded_program_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
    );
    assert_eq!(read_halfword(&loaded_program_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);
    assert_no_pending_dma(&loaded_program_entry_machine);
    assert_no_pending_dma(&restaged_real_second_iteration_machine);
}

#[test]
fn loaded_program_entry_seeded_stop_request_exact_state_handoff_matches_a_restaged_real_second_iteration_machine_through_the_synthetic_no_bios_irq_return_boundary_when_the_iwram_handler_window_remains_blank()
 {
    let (mut loaded_program_entry_machine, mut restaged_real_second_iteration_machine) =
        build_loaded_program_entry_seeded_stop_request_restaged_exact_state_loop_front_handoff_machines(true);

    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "before entering the blank-window loaded-program exact-state no-bios IRQ resume path",
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);

    let loaded_program_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut loaded_program_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary = step_machine_until_current_instruction_address(
        &mut restaged_real_second_iteration_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS,
        262_144,
    );

    assert!(loaded_program_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "at the loaded-program exact-state stop boundary before the blank-window Stop executes",
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);

    let loaded_program_stop_instruction_step = loaded_program_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_real_second_iteration_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(loaded_program_stop_instruction_step, restaged_stop_instruction_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after executing Stop before the blank-window wake request on the loaded-program exact-state resume handoff",
    );
    assert_eq!(
        loaded_program_entry_machine.arm7tdmi_low_power_state,
        Some(GbaMachineArm7tdmiLowPowerState::Stop)
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after queuing the Game Pak wake request for the blank-window loaded-program exact-state resume path",
    );

    let loaded_program_delayed_stop_step_outcome = loaded_program_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_real_second_iteration_machine.step(1).unwrap();

    assert_eq!(loaded_program_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after the first wake-delay machine step for the blank-window loaded-program exact-state resume path",
    );
    assert_eq!(
        loaded_program_entry_machine.arm7tdmi_low_power_state,
        Some(GbaMachineArm7tdmiLowPowerState::Stop)
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);

    let loaded_program_irq_entry_step_outcome = loaded_program_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_real_second_iteration_machine.step(6).unwrap();

    assert_eq!(loaded_program_irq_entry_step_outcome, restaged_irq_entry_step_outcome);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "at the synthetic no-bios IRQ entry boundary with the blank IWRAM handler window on the loaded-program exact-state resume handoff",
    );
    assert_eq!(
        read_halfword(&loaded_program_entry_machine, OWNER_ROM_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_HALFWORD_ADDRESS) & GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask()
    );
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let loaded_program_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut loaded_program_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );
    let restaged_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_real_second_iteration_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );

    assert!(loaded_program_reached_flag_service_resume_boundary);
    assert!(restaged_reached_flag_service_resume_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after the synthetic no-bios IRQ handler returns into loaded-program owner-ROM exact-state resume code with the blank IWRAM handler window",
    );
    assert_eq!(
        loaded_program_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
    );
    assert_eq!(read_halfword(&loaded_program_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&loaded_program_entry_machine);
    assert_owner_rom_no_bios_irq_handler_window_is_blank(&restaged_real_second_iteration_machine);
    assert_no_pending_dma(&loaded_program_entry_machine);
    assert_no_pending_dma(&restaged_real_second_iteration_machine);
}

#[test]
fn loaded_program_entry_seeded_stop_request_exact_state_handoff_matches_a_restaged_real_second_iteration_machine_through_the_staged_no_bios_irq_return_boundary()
 {
    let (mut loaded_program_entry_machine, mut restaged_real_second_iteration_machine) =
        build_loaded_program_entry_seeded_stop_request_restaged_exact_state_loop_front_handoff_machines(true);

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after staging the no-bios IRQ handler thunk on the loaded-program exact-state stop-wake resume handoff",
    );

    let loaded_program_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut loaded_program_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary = step_machine_until_current_instruction_address(
        &mut restaged_real_second_iteration_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS,
        262_144,
    );

    assert!(loaded_program_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "at the loaded-program exact-state stop boundary before Stop executes",
    );

    let loaded_program_stop_instruction_step = loaded_program_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_real_second_iteration_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(loaded_program_stop_instruction_step, restaged_stop_instruction_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after executing Stop on the loaded-program exact-state resume handoff",
    );
    assert_eq!(
        loaded_program_entry_machine.arm7tdmi_low_power_state,
        Some(GbaMachineArm7tdmiLowPowerState::Stop)
    );

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after queuing the Game Pak wake request on the loaded-program exact-state resume handoff",
    );

    let loaded_program_delayed_stop_step_outcome = loaded_program_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_real_second_iteration_machine.step(1).unwrap();

    assert_eq!(loaded_program_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after the first wake-delay machine step on the loaded-program exact-state resume handoff",
    );
    assert_eq!(
        loaded_program_entry_machine.arm7tdmi_low_power_state,
        Some(GbaMachineArm7tdmiLowPowerState::Stop)
    );

    let loaded_program_irq_entry_step_outcome = loaded_program_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_real_second_iteration_machine.step(6).unwrap();

    assert_eq!(loaded_program_irq_entry_step_outcome, restaged_irq_entry_step_outcome);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "at the staged no-bios IRQ entry boundary on the loaded-program exact-state resume handoff",
    );
    assert_eq!(
        read_halfword(&loaded_program_entry_machine, OWNER_ROM_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_HALFWORD_ADDRESS) & GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask()
    );

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let loaded_program_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut loaded_program_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );
    let restaged_reached_flag_service_resume_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_real_second_iteration_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2,
        262_144,
        1,
    );

    assert!(loaded_program_reached_flag_service_resume_boundary);
    assert!(restaged_reached_flag_service_resume_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "after the staged no-bios IRQ handler returns into loaded-program owner-ROM exact-state resume code",
    );
    assert_eq!(
        loaded_program_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
    );
    assert_eq!(read_halfword(&loaded_program_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_no_pending_dma(&loaded_program_entry_machine);
    assert_no_pending_dma(&restaged_real_second_iteration_machine);
}

#[test]
fn loaded_program_entry_seeded_stop_request_exact_state_handoff_matches_a_restaged_real_second_iteration_machine_through_the_next_shared_loop_reentry_callback_return_boundary_after_stop_wake_resume()
 {
    let (mut loaded_program_entry_machine, mut restaged_real_second_iteration_machine) =
        build_loaded_program_entry_seeded_stop_request_restaged_exact_state_loop_front_handoff_machines(true);

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let loaded_program_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut loaded_program_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary = step_machine_until_current_instruction_address(
        &mut restaged_real_second_iteration_machine,
        OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS,
        262_144,
    );

    assert!(loaded_program_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let loaded_program_stop_instruction_step = loaded_program_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_real_second_iteration_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(loaded_program_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let loaded_program_delayed_stop_step_outcome = loaded_program_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_real_second_iteration_machine.step(1).unwrap();

    assert_eq!(loaded_program_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let loaded_program_irq_entry_step_outcome = loaded_program_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_real_second_iteration_machine.step(6).unwrap();

    assert_eq!(loaded_program_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut loaded_program_entry_machine,
        &mut restaged_real_second_iteration_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let loaded_program_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut loaded_program_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_real_second_iteration_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(loaded_program_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "at the loaded-program exact-state iteration-return boundary before the next shared-loop reentry",
    );

    let loaded_program_iteration_return_step = loaded_program_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_real_second_iteration_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(loaded_program_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "at the loaded-program exact-state next shared-loop entry boundary after the iteration return",
    );
    assert_eq!(
        loaded_program_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    let loaded_program_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut loaded_program_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_real_second_iteration_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(loaded_program_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &loaded_program_entry_machine,
        &restaged_real_second_iteration_machine,
        "at the loaded-program exact-state next shared-loop callback-return boundary after stop-wake resume",
    );
    assert_eq!(
        loaded_program_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_no_pending_dma(&loaded_program_entry_machine);
    assert_no_pending_dma(&restaged_real_second_iteration_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_following_real_tail_prepare_return_boundary_after_the_next_real_shared_loop_callback_return_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );

    let full_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_loop_front_completion_boundary);
    assert!(restaged_reached_following_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following loop-front completion boundary after the next shared-loop callback return",
    );

    let full_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_tail_prepare_return_boundary);
    assert!(restaged_reached_following_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following tail-prepare return boundary after the next shared-loop callback return",
    );

    let full_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_mode_two_return_boundary);
    assert!(restaged_reached_following_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following mode-two return boundary after the next shared-loop callback return",
    );

    let full_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_loop_front_completion_boundary);
    assert!(restaged_reached_next_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real loop-front completion boundary after the following mode-two return",
    );

    let full_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_iteration_return_boundary);
    assert!(restaged_reached_next_real_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real iteration-return boundary after the following mode-two return",
    );

    let full_next_real_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_next_real_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_next_real_iteration_return_step, restaged_next_real_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop entry boundary after the next real iteration return",
    );

    let full_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_real_callback_return_boundary);
    assert!(restaged_reached_next_real_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop callback-return boundary after the next real iteration return",
    );

    let full_reached_following_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_loop_front_completion_boundary);
    assert!(restaged_reached_following_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real loop-front completion boundary after the next real shared-loop callback return",
    );

    let full_reached_following_real_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_tail_prepare_return_boundary);
    assert!(restaged_reached_following_real_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real tail-prepare return boundary after the next real shared-loop callback return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000001)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_following_real_mode_two_return_boundary_after_the_next_real_shared_loop_callback_return_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );

    let full_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_loop_front_completion_boundary);
    assert!(restaged_reached_following_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following loop-front completion boundary after the next shared-loop callback return",
    );

    let full_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_tail_prepare_return_boundary);
    assert!(restaged_reached_following_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following tail-prepare return boundary after the next shared-loop callback return",
    );

    let full_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_mode_two_return_boundary);
    assert!(restaged_reached_following_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following mode-two return boundary after the next shared-loop callback return",
    );

    let full_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_loop_front_completion_boundary);
    assert!(restaged_reached_next_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real loop-front completion boundary after the following mode-two return",
    );

    let full_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_iteration_return_boundary);
    assert!(restaged_reached_next_real_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real iteration-return boundary after the following mode-two return",
    );

    let full_next_real_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_next_real_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_next_real_iteration_return_step, restaged_next_real_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop entry boundary after the next real iteration return",
    );

    let full_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_real_callback_return_boundary);
    assert!(restaged_reached_next_real_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop callback-return boundary after the next real iteration return",
    );

    let full_reached_following_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_loop_front_completion_boundary);
    assert!(restaged_reached_following_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real loop-front completion boundary after the next real shared-loop callback return",
    );

    let full_reached_following_real_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_tail_prepare_return_boundary);
    assert!(restaged_reached_following_real_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real tail-prepare return boundary after the next real shared-loop callback return",
    );

    let full_reached_following_real_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_mode_two_return_boundary);
    assert!(restaged_reached_following_real_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real mode-two return boundary after the next real shared-loop callback return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000001)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_next_real_loop_front_completion_boundary_after_the_following_real_mode_two_return_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );

    let full_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_loop_front_completion_boundary);
    assert!(restaged_reached_following_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following loop-front completion boundary after the next shared-loop callback return",
    );

    let full_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_tail_prepare_return_boundary);
    assert!(restaged_reached_following_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following tail-prepare return boundary after the next shared-loop callback return",
    );

    let full_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_mode_two_return_boundary);
    assert!(restaged_reached_following_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following mode-two return boundary after the next shared-loop callback return",
    );

    let full_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_loop_front_completion_boundary);
    assert!(restaged_reached_next_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real loop-front completion boundary after the following mode-two return",
    );

    let full_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_iteration_return_boundary);
    assert!(restaged_reached_next_real_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real iteration-return boundary after the following mode-two return",
    );

    let full_next_real_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_next_real_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_next_real_iteration_return_step, restaged_next_real_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop entry boundary after the next real iteration return",
    );

    let full_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_real_callback_return_boundary);
    assert!(restaged_reached_next_real_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop callback-return boundary after the next real iteration return",
    );

    let full_reached_following_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_loop_front_completion_boundary);
    assert!(restaged_reached_following_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real loop-front completion boundary after the next real shared-loop callback return",
    );

    let full_reached_following_real_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_tail_prepare_return_boundary);
    assert!(restaged_reached_following_real_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real tail-prepare return boundary after the next real shared-loop callback return",
    );

    let full_reached_following_real_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_mode_two_return_boundary);
    assert!(restaged_reached_following_real_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real mode-two return boundary after the next real shared-loop callback return",
    );

    let full_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_loop_front_completion_boundary);
    assert!(restaged_reached_next_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real loop-front completion boundary after the following real mode-two return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000001)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_mode_two_return_boundary_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_tail_prepare_return_boundary);
    assert!(restaged_reached_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the tail-prepare return boundary after the staged IRQ return",
    );

    let full_reached_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_mode_two_return_boundary);
    assert!(restaged_reached_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the mode-two return boundary after the staged IRQ return",
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
    );
    assert_ne!(read_word(&full_startup_entry_machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS), 0xFFFF_FFFF);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS), 0x8304);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS), 0x2222);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0001);
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_MODE_TWO_CARRYOVER_BYTE_ADDRESS)
            .unwrap(),
        0x22
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS)
            .unwrap(),
        0x0A
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS)
            .unwrap(),
        0x02
    );
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS), 0x03FF);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_real_loop_front_resume_completion_boundary()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_loop_front_completion_boundary);
    assert!(restaged_reached_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the real loop-front completion boundary after the staged IRQ return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS), 0x8304);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS), 0x2222);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS)
            .unwrap(),
        0x0A
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS)
            .unwrap(),
        0x02
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000001)")
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_iteration_return_boundary_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary after the staged IRQ return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS), 0x8304);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS), 0x2222);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0001);
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS
    );
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS),
        0x0000_0200
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4),
        0x0000
    );
    assert_eq!(
        read_halfword(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6),
        0x0000
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS)
            .unwrap(),
        0x00
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        0xB0
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000001)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_next_shared_loop_reentry_callback_return_boundary_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_following_loop_front_completion_boundary_after_the_next_shared_loop_callback_return_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );

    let full_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_loop_front_completion_boundary);
    assert!(restaged_reached_following_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following loop-front completion boundary after the next shared-loop callback return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_following_tail_prepare_return_boundary_after_the_next_shared_loop_callback_return_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );

    let full_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_loop_front_completion_boundary);
    assert!(restaged_reached_following_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following loop-front completion boundary after the next shared-loop callback return",
    );

    let full_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_tail_prepare_return_boundary);
    assert!(restaged_reached_following_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following tail-prepare return boundary after the next shared-loop callback return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_following_mode_two_return_boundary_after_the_next_shared_loop_callback_return_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );

    let full_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_loop_front_completion_boundary);
    assert!(restaged_reached_following_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following loop-front completion boundary after the next shared-loop callback return",
    );

    let full_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_tail_prepare_return_boundary);
    assert!(restaged_reached_following_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following tail-prepare return boundary after the next shared-loop callback return",
    );

    let full_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_mode_two_return_boundary);
    assert!(restaged_reached_following_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following mode-two return boundary after the next shared-loop callback return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS), 0x8304);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS), 0x2222);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0002);
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_MODE_TWO_CARRYOVER_BYTE_ADDRESS)
            .unwrap(),
        0x22
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS)
            .unwrap(),
        0x0A
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS)
            .unwrap(),
        0x02
    );
    assert_eq!(read_halfword(&full_startup_entry_machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS), 0x03FF);
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_next_real_loop_front_completion_boundary_after_the_following_mode_two_return_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );

    let full_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_loop_front_completion_boundary);
    assert!(restaged_reached_following_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following loop-front completion boundary after the next shared-loop callback return",
    );

    let full_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_tail_prepare_return_boundary);
    assert!(restaged_reached_following_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following tail-prepare return boundary after the next shared-loop callback return",
    );

    let full_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_mode_two_return_boundary);
    assert!(restaged_reached_following_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following mode-two return boundary after the next shared-loop callback return",
    );

    let full_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_loop_front_completion_boundary);
    assert!(restaged_reached_next_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real loop-front completion boundary after the following mode-two return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000001)")
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_next_real_iteration_return_boundary_after_the_following_mode_two_return_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );

    let full_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_loop_front_completion_boundary);
    assert!(restaged_reached_following_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following loop-front completion boundary after the next shared-loop callback return",
    );

    let full_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_tail_prepare_return_boundary);
    assert!(restaged_reached_following_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following tail-prepare return boundary after the next shared-loop callback return",
    );

    let full_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_mode_two_return_boundary);
    assert!(restaged_reached_following_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following mode-two return boundary after the next shared-loop callback return",
    );

    let full_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_loop_front_completion_boundary);
    assert!(restaged_reached_next_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real loop-front completion boundary after the following mode-two return",
    );

    let full_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_iteration_return_boundary);
    assert!(restaged_reached_next_real_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real iteration-return boundary after the following mode-two return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS), 0x0000_0003);
    assert_eq!(
        read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000001)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_next_real_shared_loop_callback_return_boundary_after_the_next_real_iteration_return_after_the_following_mode_two_return_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );

    let full_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_loop_front_completion_boundary);
    assert!(restaged_reached_following_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following loop-front completion boundary after the next shared-loop callback return",
    );

    let full_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_tail_prepare_return_boundary);
    assert!(restaged_reached_following_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following tail-prepare return boundary after the next shared-loop callback return",
    );

    let full_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_mode_two_return_boundary);
    assert!(restaged_reached_following_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following mode-two return boundary after the next shared-loop callback return",
    );

    let full_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_loop_front_completion_boundary);
    assert!(restaged_reached_next_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real loop-front completion boundary after the following mode-two return",
    );

    let full_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_iteration_return_boundary);
    assert!(restaged_reached_next_real_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real iteration-return boundary after the following mode-two return",
    );

    let full_next_real_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_next_real_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_next_real_iteration_return_step, restaged_next_real_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop entry boundary after the next real iteration return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS)
    );

    let full_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_real_callback_return_boundary);
    assert!(restaged_reached_next_real_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop callback-return boundary after the next real iteration return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000001)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_following_real_loop_front_completion_boundary_after_the_next_real_shared_loop_callback_return_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );

    let full_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_loop_front_completion_boundary);
    assert!(restaged_reached_following_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following loop-front completion boundary after the next shared-loop callback return",
    );

    let full_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_tail_prepare_return_boundary);
    assert!(restaged_reached_following_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following tail-prepare return boundary after the next shared-loop callback return",
    );

    let full_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_mode_two_return_boundary);
    assert!(restaged_reached_following_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following mode-two return boundary after the next shared-loop callback return",
    );

    let full_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_loop_front_completion_boundary);
    assert!(restaged_reached_next_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real loop-front completion boundary after the following mode-two return",
    );

    let full_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_iteration_return_boundary);
    assert!(restaged_reached_next_real_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real iteration-return boundary after the following mode-two return",
    );

    let full_next_real_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_next_real_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_next_real_iteration_return_step, restaged_next_real_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop entry boundary after the next real iteration return",
    );

    let full_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_real_callback_return_boundary);
    assert!(restaged_reached_next_real_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop callback-return boundary after the next real iteration return",
    );

    let full_reached_following_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_loop_front_completion_boundary);
    assert!(restaged_reached_following_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real loop-front completion boundary after the next real shared-loop callback return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000001)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}

#[test]
fn owner_rom_startup_entry_seeded_stop_request_current_loop_front_handoff_matches_a_restaged_loop_front_machine_through_the_following_real_tail_final_service_return_boundary_after_the_next_real_shared_loop_callback_return_after_stop_wake_resume()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        stage_owner_rom_no_bios_irq_handler_callback_thunk(machine);
    }

    let full_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut full_startup_entry_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);
    let restaged_reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut restaged_loop_front_machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(full_reached_flag_service_stop_boundary);
    assert!(restaged_reached_flag_service_stop_boundary);

    let full_stop_instruction_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_stop_instruction_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_stop_instruction_step, restaged_stop_instruction_step);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        machine.request_game_pak_interrupt().unwrap();
    }

    let full_delayed_stop_step_outcome = full_startup_entry_machine.step(1).unwrap();
    let restaged_delayed_stop_step_outcome = restaged_loop_front_machine.step(1).unwrap();

    assert_eq!(full_delayed_stop_step_outcome, restaged_delayed_stop_step_outcome);

    let full_irq_entry_step_outcome = full_startup_entry_machine.step(6).unwrap();
    let restaged_irq_entry_step_outcome = restaged_loop_front_machine.step(6).unwrap();

    assert_eq!(full_irq_entry_step_outcome, restaged_irq_entry_step_outcome);

    for machine in [
        &mut full_startup_entry_machine,
        &mut restaged_loop_front_machine,
    ] {
        write_halfword(machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());
    }

    let full_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_iteration_return_boundary);
    assert!(restaged_reached_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the iteration-return boundary before the next shared-loop reentry",
    );

    let full_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_iteration_return_step, restaged_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop entry boundary after the iteration return",
    );

    let full_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_callback_return_boundary);
    assert!(restaged_reached_next_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next shared-loop callback-return boundary after stop-wake resume",
    );

    let full_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_loop_front_completion_boundary);
    assert!(restaged_reached_following_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following loop-front completion boundary after the next shared-loop callback return",
    );

    let full_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_tail_prepare_return_boundary);
    assert!(restaged_reached_following_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following tail-prepare return boundary after the next shared-loop callback return",
    );

    let full_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_mode_two_return_boundary);
    assert!(restaged_reached_following_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following mode-two return boundary after the next shared-loop callback return",
    );

    let full_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_loop_front_completion_boundary);
    assert!(restaged_reached_next_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real loop-front completion boundary after the following mode-two return",
    );

    let full_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );
    let restaged_reached_next_real_iteration_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS,
        524_288,
        1,
    );

    assert!(full_reached_next_real_iteration_return_boundary);
    assert!(restaged_reached_next_real_iteration_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real iteration-return boundary after the following mode-two return",
    );

    let full_next_real_iteration_return_step = full_startup_entry_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();
    let restaged_next_real_iteration_return_step = restaged_loop_front_machine
        .execute_next_arm7tdmi_instruction()
        .unwrap();

    assert_eq!(full_next_real_iteration_return_step, restaged_next_real_iteration_return_step);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop entry boundary after the next real iteration return",
    );

    let full_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_next_real_callback_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_next_real_callback_return_boundary);
    assert!(restaged_reached_next_real_callback_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the next real shared-loop callback-return boundary after the next real iteration return",
    );

    let full_reached_following_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_loop_front_completion_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_loop_front_completion_boundary);
    assert!(restaged_reached_following_real_loop_front_completion_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real loop-front completion boundary after the next real shared-loop callback return",
    );

    let full_reached_following_real_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_tail_prepare_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_tail_prepare_return_boundary);
    assert!(restaged_reached_following_real_tail_prepare_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real tail-prepare return boundary after the next real shared-loop callback return",
    );

    let full_reached_following_real_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_mode_two_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_mode_two_return_boundary);
    assert!(restaged_reached_following_real_mode_two_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real mode-two return boundary after the next real shared-loop callback return",
    );

    let full_reached_following_real_tail_final_service_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut full_startup_entry_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_RETURN_ADDRESS,
        262_144,
        1,
    );
    let restaged_reached_following_real_tail_final_service_return_boundary = step_machine_until_current_instruction_address_with_machine_steps(
        &mut restaged_loop_front_machine,
        OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_RETURN_ADDRESS,
        262_144,
        1,
    );

    assert!(full_reached_following_real_tail_final_service_return_boundary);
    assert!(restaged_reached_following_real_tail_final_service_return_boundary);
    assert_seeded_stop_request_machine_surfaces_match(
        &full_startup_entry_machine,
        &restaged_loop_front_machine,
        "at the following real tail-final-service return boundary after the next real shared-loop callback return",
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_RETURN_ADDRESS)
    );
    assert_eq!(full_startup_entry_machine.arm7tdmi_low_power_state, None);
    assert_eq!(full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        0x7F
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000001)")
    );
    assert_no_pending_dma(&full_startup_entry_machine);
    assert_no_pending_dma(&restaged_loop_front_machine);
}
