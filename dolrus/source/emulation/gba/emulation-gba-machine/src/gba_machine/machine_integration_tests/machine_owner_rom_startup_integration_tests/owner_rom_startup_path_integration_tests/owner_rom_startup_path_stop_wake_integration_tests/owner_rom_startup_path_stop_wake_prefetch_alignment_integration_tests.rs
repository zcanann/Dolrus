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
fn owner_rom_startup_entry_seeded_stop_request_reaches_prefetch_timing_alignment_at_0x08019a66_but_only_the_restaged_path_reaches_the_real_stop_boundary() {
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
