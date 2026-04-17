use emulation_gba_io::{GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_io_halfword, read_word};
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, OWNER_ROM_IO_IF_HALFWORD_ADDRESS,
    OWNER_ROM_IO_IME_HALFWORD_ADDRESS, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS,
};
use super::super::owner_rom_startup_machine_state_support::step_machine_until_current_instruction_address;
use super::owner_rom_startup_path_stop_wake_test_support::{
    OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS, build_seeded_stop_request_machines_after_callback_return_suffix,
    read_arm7tdmi_general_register_values, restage_seeded_stop_request_current_loop_front_handoff,
};

fn build_seeded_stop_request_restaged_loop_front_handoff_machines() -> (super::GbaMachine, super::GbaMachine) {
    let (full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_machines_after_callback_return_suffix();

    restage_seeded_stop_request_current_loop_front_handoff(&mut restaged_loop_front_machine);

    (full_startup_entry_machine, restaged_loop_front_machine)
}

#[test]
#[ignore = "Obsolete after the restaged loop-front path started from the seeded startup waitstate surface."]
fn owner_rom_startup_entry_seeded_stop_request_live_fetch_surface_alignment_diverges_four_instructions_later_only_in_game_pak_prefetch_credit() {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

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
fn owner_rom_startup_entry_seeded_stop_request_reaches_prefetch_timing_alignment_at_0x08019a66_and_both_paths_reach_the_real_stop_boundary_once_real_flag_service_bytes_stay_live()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for _instruction_index in 0..4usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET)
    );
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET)
    );
    assert_eq!(
        read_io_halfword(&full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword(&restaged_loop_front_machine, GBA_IO_REGISTER_WAITCNT_OFFSET)
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
        restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state
    );

    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap()
    );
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

    assert!(full_reached_stop_boundary);
    assert!(restaged_reached_stop_boundary);
    assert_eq!(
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
fn owner_rom_startup_entry_seeded_stop_request_prefetch_credit_recreation_matches_the_next_instruction_timing_once_current_loop_front_waitstate_surface_is_restaged()
 {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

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
fn owner_rom_startup_entry_seeded_stop_request_matches_the_restaged_path_through_the_real_stop_boundary_after_0x08019a66() {
    let (mut full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_restaged_loop_front_handoff_machines();

    for _instruction_index in 0..4usize {
        full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
    }

    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap()
    );
    assert_eq!(
        full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address(),
        Some(OWNER_ROM_SEEDED_STOP_REQUEST_PREFETCH_DIVERGENCE_ADDRESS)
    );

    for compared_instruction_index in 0..256usize {
        if full_startup_entry_machine
            .runtime_state()
            .unwrap()
            .current_instruction_address()
            == Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
        {
            assert_eq!(
                restaged_loop_front_machine
                    .runtime_state()
                    .unwrap()
                    .current_instruction_address(),
                Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
            );
            return;
        }

        let full_runtime_state_before_step = full_startup_entry_machine.runtime_state().unwrap();
        let restaged_runtime_state_before_step = restaged_loop_front_machine.runtime_state().unwrap();
        let full_registers_before_step = read_arm7tdmi_general_register_values(&full_startup_entry_machine);
        let restaged_registers_before_step = read_arm7tdmi_general_register_values(&restaged_loop_front_machine);

        let full_instruction_step = full_startup_entry_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();
        let restaged_instruction_step = restaged_loop_front_machine
            .execute_next_arm7tdmi_instruction()
            .unwrap();

        let full_runtime_state_after_step = full_startup_entry_machine.runtime_state().unwrap();
        let restaged_runtime_state_after_step = restaged_loop_front_machine.runtime_state().unwrap();
        let full_registers_after_step = read_arm7tdmi_general_register_values(&full_startup_entry_machine);
        let restaged_registers_after_step = read_arm7tdmi_general_register_values(&restaged_loop_front_machine);
        let full_recent_hle_interrupts_after_step = full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap();
        let restaged_recent_hle_interrupts_after_step = restaged_loop_front_machine
            .recent_hle_software_interrupt_state()
            .unwrap();
        let irq_entry_delay_cycles_match =
            full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles == restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles;
        let active_game_pak_irq_entry_delay_cycles_match =
            full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles == restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles;
        let pending_game_pak_irq_entry_delay_cycles_match =
            full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles == restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles;
        let ewram_backup_match = read_halfword(&full_startup_entry_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS)
            == read_halfword(&restaged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS);
        let io_keycnt_match = read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS)
            == read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS);
        let io_ie_match = read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS)
            == read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS);
        let io_if_match = read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS)
            == read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS);
        let io_ime_match = read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS)
            == read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS);
        let runtime_hardware_flag_match = full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap()
            == restaged_loop_front_machine
                .memory_map
                .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
                .unwrap();
        let runtime_loop_counter_match = read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS)
            == read_word(&restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS);

        let steps_match = full_instruction_step == restaged_instruction_step;
        let states_before_match = full_runtime_state_before_step == restaged_runtime_state_before_step;
        let states_after_match = full_runtime_state_after_step == restaged_runtime_state_after_step;
        let registers_before_match = full_registers_before_step == restaged_registers_before_step;
        let registers_after_match = full_registers_after_step == restaged_registers_after_step;
        let low_power_states_match = full_startup_entry_machine.arm7tdmi_low_power_state == restaged_loop_front_machine.arm7tdmi_low_power_state;
        let prefetch_states_match = full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state == restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state;
        let sequential_fetch_queues_match =
            full_startup_entry_machine.arm7tdmi_sequential_fetch_queue == restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue;
        let next_fetch_flags_match = full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential
            == restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential;

        if steps_match
            && states_before_match
            && states_after_match
            && registers_before_match
            && registers_after_match
            && low_power_states_match
            && prefetch_states_match
            && sequential_fetch_queues_match
            && next_fetch_flags_match
            && irq_entry_delay_cycles_match
            && active_game_pak_irq_entry_delay_cycles_match
            && pending_game_pak_irq_entry_delay_cycles_match
            && ewram_backup_match
            && io_keycnt_match
            && io_ie_match
            && io_if_match
            && io_ime_match
            && runtime_hardware_flag_match
            && runtime_loop_counter_match
        {
            continue;
        }

        let full_execution_report = full_startup_entry_machine
            .execution_diagnostic_report()
            .unwrap();
        let restaged_execution_report = restaged_loop_front_machine
            .execution_diagnostic_report()
            .unwrap();

        panic!(
            "first post-alignment divergence after compared instruction {compared_instruction_index}\n\
            steps_match={steps_match}\n\
            states_before_match={states_before_match}\n\
            states_after_match={states_after_match}\n\
            registers_before_match={registers_before_match}\n\
            registers_after_match={registers_after_match}\n\
            low_power_states_match={low_power_states_match}\n\
            prefetch_states_match={prefetch_states_match}\n\
            sequential_fetch_queues_match={sequential_fetch_queues_match}\n\
            next_fetch_flags_match={next_fetch_flags_match}\n\
            irq_entry_delay_cycles_match={irq_entry_delay_cycles_match}\n\
            active_game_pak_irq_entry_delay_cycles_match={active_game_pak_irq_entry_delay_cycles_match}\n\
            pending_game_pak_irq_entry_delay_cycles_match={pending_game_pak_irq_entry_delay_cycles_match}\n\
            ewram_backup_match={ewram_backup_match}\n\
            io_keycnt_match={io_keycnt_match}\n\
            io_ie_match={io_ie_match}\n\
            io_if_match={io_if_match}\n\
            io_ime_match={io_ime_match}\n\
            runtime_hardware_flag_match={runtime_hardware_flag_match}\n\
            runtime_loop_counter_match={runtime_loop_counter_match}\n\
            full step: {full_instruction_step:#?}\n\
            restaged step: {restaged_instruction_step:#?}\n\
            full runtime before: {full_runtime_state_before_step:#?}\n\
            restaged runtime before: {restaged_runtime_state_before_step:#?}\n\
            full runtime after: {full_runtime_state_after_step:#?}\n\
            restaged runtime after: {restaged_runtime_state_after_step:#?}\n\
            full registers before: {full_registers_before_step:#?}\n\
            restaged registers before: {restaged_registers_before_step:#?}\n\
            full registers after: {full_registers_after_step:#?}\n\
            restaged registers after: {restaged_registers_after_step:#?}\n\
            full low power: {:#?}\n\
            restaged low power: {:#?}\n\
            full prefetch: {:#?}\n\
            restaged prefetch: {:#?}\n\
            full sequential fetch queue: {:#?}\n\
            restaged sequential fetch queue: {:#?}\n\
            full next fetch sequential: {}\n\
            restaged next fetch sequential: {}\n\
            full irq entry delay cycles: {:#?}\n\
            restaged irq entry delay cycles: {:#?}\n\
            full active game pak irq entry delay cycles: {:#?}\n\
            restaged active game pak irq entry delay cycles: {:#?}\n\
            full pending game pak irq entry delay cycles: {:#?}\n\
            restaged pending game pak irq entry delay cycles: {:#?}\n\
            full EWRAM backup: {:#06X}\n\
            restaged EWRAM backup: {:#06X}\n\
            full KEYCNT: {:#06X}\n\
            restaged KEYCNT: {:#06X}\n\
            full IE: {:#06X}\n\
            restaged IE: {:#06X}\n\
            full IF: {:#06X}\n\
            restaged IF: {:#06X}\n\
            full IME: {:#06X}\n\
            restaged IME: {:#06X}\n\
            full runtime hardware flag: {:#04X}\n\
            restaged runtime hardware flag: {:#04X}\n\
            full runtime loop counter: {:#010X}\n\
            restaged runtime loop counter: {:#010X}\n\
            full HLE interrupts after: {:#?}\n\
            restaged HLE interrupts after: {:#?}\n\
            full current fetch window:\n{}\n\
            restaged current fetch window:\n{}\n\
            full recent data loads:\n{}\n\
            restaged recent data loads:\n{}\n\
            full recent data stores:\n{}\n\
            restaged recent data stores:\n{}\n\
            full recent register writes:\n{}\n\
            restaged recent register writes:\n{}\n\
            full recent control transfers:\n{}\n\
            restaged recent control transfers:\n{}",
            full_startup_entry_machine.arm7tdmi_low_power_state,
            restaged_loop_front_machine.arm7tdmi_low_power_state,
            full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state,
            restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state,
            full_startup_entry_machine.arm7tdmi_sequential_fetch_queue,
            restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue,
            full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential,
            restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential,
            full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
            restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
            full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles,
            restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles,
            full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles,
            restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles,
            read_halfword(&full_startup_entry_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
            read_halfword(&restaged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
            read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
            read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
            read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
            read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
            read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS),
            read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS),
            read_halfword(&full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
            read_halfword(&restaged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
            full_startup_entry_machine
                .memory_map
                .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
                .unwrap(),
            restaged_loop_front_machine
                .memory_map
                .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
                .unwrap(),
            read_word(&full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
            read_word(&restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
            full_recent_hle_interrupts_after_step,
            restaged_recent_hle_interrupts_after_step,
            full_execution_report.current_fetch_window_report(),
            restaged_execution_report.current_fetch_window_report(),
            full_execution_report.recent_data_load_report(),
            restaged_execution_report.recent_data_load_report(),
            full_execution_report.recent_data_store_report(),
            restaged_execution_report.recent_data_store_report(),
            full_execution_report.recent_general_register_write_report(),
            restaged_execution_report.recent_general_register_write_report(),
            full_execution_report.recent_control_transfer_report(),
            restaged_execution_report.recent_control_transfer_report(),
        );
    }

    panic!("seeded stop-request machines did not reach the real stop boundary within the compared post-alignment window");
}
