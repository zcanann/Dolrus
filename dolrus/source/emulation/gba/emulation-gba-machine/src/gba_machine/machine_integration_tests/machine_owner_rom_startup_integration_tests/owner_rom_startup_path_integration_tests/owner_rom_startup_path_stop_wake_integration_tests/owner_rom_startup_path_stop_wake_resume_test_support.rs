use emulation_gba_io::{GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::super::super::machine_test_support::{read_halfword, read_io_halfword, read_word};
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, OWNER_ROM_IO_IF_HALFWORD_ADDRESS,
    OWNER_ROM_IO_IME_HALFWORD_ADDRESS, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_COUNTDOWN_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_OUTPUT_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_RELOAD_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_STATE_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TAIL_MODE_TWO_CARRYOVER_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP0_REPEAT_COUNTDOWN_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP1_REPEAT_COUNTDOWN_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP2_REPEAT_COUNTDOWN_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP3_REPEAT_COUNTDOWN_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_PRESSED_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_RELEASED_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_BASE_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_DESCRIPTOR_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_PENDING_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_TRANSFORM_FLAGS_BYTE_ADDRESS,
    OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::owner_rom_startup_path_stop_wake_test_support::{
    advance_seeded_stop_request_machines_past_callback_return_suffix, build_loaded_program_entry_seeded_stop_request_real_second_iteration_reentry_machines,
    build_seeded_stop_request_machines_after_callback_return_suffix, read_arm7tdmi_general_register_values,
    restage_seeded_stop_request_current_loop_front_handoff, restage_seeded_stop_request_real_current_loop_front_exact_state_handoff,
    restage_seeded_stop_request_real_current_loop_front_handoff,
};

pub(super) fn build_seeded_stop_request_restaged_loop_front_handoff_machines() -> (super::GbaMachine, super::GbaMachine) {
    let (full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_machines_after_callback_return_suffix();

    restage_seeded_stop_request_current_loop_front_handoff(&mut restaged_loop_front_machine);
    super::reload_owner_rom_startup_entry_machine_cartridge_with_real_flag_service_bytes_and_live_loop_front_bytes(&mut restaged_loop_front_machine);

    (full_startup_entry_machine, restaged_loop_front_machine)
}

pub(super) fn build_loaded_program_entry_seeded_stop_request_restaged_loop_front_handoff_machines(
    include_eeprom_media: bool
) -> (super::GbaMachine, super::GbaMachine) {
    let (mut loaded_program_entry_machine, mut restaged_loop_front_machine) =
        build_loaded_program_entry_seeded_stop_request_real_second_iteration_reentry_machines(include_eeprom_media);

    advance_seeded_stop_request_machines_past_callback_return_suffix(&mut loaded_program_entry_machine, &mut restaged_loop_front_machine);
    if include_eeprom_media {
        super::reload_owner_rom_startup_entry_machine_cartridge_with_real_flag_service_bytes_live_loop_front_bytes_and_eeprom_signature(
            &mut loaded_program_entry_machine,
        );
    } else {
        super::reload_owner_rom_startup_entry_machine_cartridge_with_real_flag_service_bytes_and_live_loop_front_bytes(&mut loaded_program_entry_machine);
    }
    restage_seeded_stop_request_real_current_loop_front_handoff(&mut restaged_loop_front_machine);
    super::reload_owner_rom_startup_entry_machine_cartridge_with_real_flag_service_bytes_and_live_loop_front_bytes(&mut restaged_loop_front_machine);

    (loaded_program_entry_machine, restaged_loop_front_machine)
}

pub(super) fn build_loaded_program_entry_seeded_stop_request_restaged_exact_state_loop_front_handoff_machines(
    include_eeprom_media: bool
) -> (super::GbaMachine, super::GbaMachine) {
    let (loaded_program_entry_machine, mut restaged_loop_front_machine) =
        build_loaded_program_entry_seeded_stop_request_restaged_loop_front_handoff_machines(include_eeprom_media);

    restage_seeded_stop_request_real_current_loop_front_exact_state_handoff(&loaded_program_entry_machine, &mut restaged_loop_front_machine);

    (loaded_program_entry_machine, restaged_loop_front_machine)
}

fn assert_seeded_stop_request_machine_non_register_surfaces_match_internal(
    full_startup_entry_machine: &super::GbaMachine,
    restaged_loop_front_machine: &super::GbaMachine,
    comparison_context: &str,
    include_live_fetch_surface: bool,
    include_program_status_surface: bool,
) {
    assert_eq!(
        full_startup_entry_machine.runtime_state().unwrap(),
        restaged_loop_front_machine.runtime_state().unwrap(),
        "runtime state diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_low_power_state, restaged_loop_front_machine.arm7tdmi_low_power_state,
        "low-power state diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_irq_entry_delay_remaining_cycles, restaged_loop_front_machine.arm7tdmi_irq_entry_delay_remaining_cycles,
        "IRQ entry delay diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.active_game_pak_irq_entry_delay_cycles, restaged_loop_front_machine.active_game_pak_irq_entry_delay_cycles,
        "active Game Pak IRQ delay diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.pending_game_pak_irq_entry_delay_cycles, restaged_loop_front_machine.pending_game_pak_irq_entry_delay_cycles,
        "pending Game Pak IRQ delay diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_cycle_overrun, restaged_loop_front_machine.arm7tdmi_cycle_overrun,
        "ARM7TDMI cycle overrun diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_audio_mmio_replay_overrun, restaged_loop_front_machine.arm7tdmi_audio_mmio_replay_overrun,
        "pending audio MMIO replay overrun diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.staged_multiboot_payload_byte_count, restaged_loop_front_machine.staged_multiboot_payload_byte_count,
        "staged multiboot payload byte count diverged {comparison_context}"
    );
    if include_program_status_surface {
        assert_eq!(
            full_startup_entry_machine
                .arm7tdmi_register_file()
                .program_status_register()
                .bits(),
            restaged_loop_front_machine
                .arm7tdmi_register_file()
                .program_status_register()
                .bits(),
            "program status register diverged {comparison_context}"
        );
        assert_eq!(
            full_startup_entry_machine
                .arm7tdmi_register_file()
                .saved_program_status_register()
                .ok()
                .map(|saved_program_status_register| saved_program_status_register.bits()),
            restaged_loop_front_machine
                .arm7tdmi_register_file()
                .saved_program_status_register()
                .ok()
                .map(|saved_program_status_register| saved_program_status_register.bits()),
            "saved program status register diverged {comparison_context}"
        );
    }
    if include_live_fetch_surface {
        assert_eq!(
            full_startup_entry_machine.arm7tdmi_game_pak_prefetch_state, restaged_loop_front_machine.arm7tdmi_game_pak_prefetch_state,
            "Game Pak prefetch state diverged {comparison_context}"
        );
        assert_eq!(
            full_startup_entry_machine.arm7tdmi_sequential_fetch_queue, restaged_loop_front_machine.arm7tdmi_sequential_fetch_queue,
            "sequential fetch queue diverged {comparison_context}"
        );
        assert_eq!(
            full_startup_entry_machine.arm7tdmi_next_instruction_fetch_is_sequential, restaged_loop_front_machine.arm7tdmi_next_instruction_fetch_is_sequential,
            "next-instruction fetch mode diverged {comparison_context}"
        );
    }
    assert_eq!(
        full_startup_entry_machine.display_state().unwrap(),
        restaged_loop_front_machine.display_state().unwrap(),
        "display state diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.visible_frame(),
        restaged_loop_front_machine.visible_frame(),
        "visible frame diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.completed_frame(),
        restaged_loop_front_machine.completed_frame(),
        "completed frame diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.next_completed_frame_index(),
        restaged_loop_front_machine.next_completed_frame_index(),
        "next completed frame index diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .recent_hle_software_interrupt_state()
            .unwrap(),
        restaged_loop_front_machine
            .recent_hle_software_interrupt_state()
            .unwrap(),
        "recent HLE software interrupt history diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS),
        "flag-service backup diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS),
        "KEYCNT diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS),
        "IE diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS),
        "IF diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS),
        "IME diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS),
        "SOUNDBIAS diverged {comparison_context}"
    );
    assert_eq!(
        read_io_halfword(full_startup_entry_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
        read_io_halfword(restaged_loop_front_machine, GBA_IO_REGISTER_WAITCNT_OFFSET),
        "WAITCNT diverged {comparison_context}"
    );
    assert_eq!(
        read_io_halfword(full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET),
        read_io_halfword(restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET),
        "hidden EXWAITCNT low diverged {comparison_context}"
    );
    assert_eq!(
        read_io_halfword(full_startup_entry_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET),
        read_io_halfword(restaged_loop_front_machine, GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET),
        "hidden EXWAITCNT high diverged {comparison_context}"
    );
    assert_eq!(
        read_io_halfword(full_startup_entry_machine, GBA_IO_REGISTER_KEYINPUT_OFFSET),
        read_io_halfword(restaged_loop_front_machine, GBA_IO_REGISTER_KEYINPUT_OFFSET),
        "KEYINPUT diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS)
            .unwrap(),
        "runtime hardware flag diverged {comparison_context}"
    );
    assert_eq!(
        read_word(full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        read_word(restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS),
        "runtime loop counter diverged {comparison_context}"
    );
    assert_eq!(
        read_word(full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS),
        read_word(restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_PROGRESS_WORD_ADDRESS),
        "runtime loop progress diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_OPTION_HALFWORD_ADDRESS),
        "runtime option halfword diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
            .unwrap(),
        "runtime loop gate diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_CLEAR_BYTE_ADDRESS)
            .unwrap(),
        "runtime loop tail-clear byte diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_MODE_TWO_CARRYOVER_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_TAIL_MODE_TWO_CARRYOVER_BYTE_ADDRESS)
            .unwrap(),
        "runtime loop tail mode-two carryover byte diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_OUTPUT_FLAG_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_OUTPUT_FLAG_BYTE_ADDRESS)
            .unwrap(),
        "runtime loop first-service output flag diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_STATE_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_STATE_BYTE_ADDRESS)
            .unwrap(),
        "runtime loop first-service state diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_RELOAD_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_RELOAD_HALFWORD_ADDRESS),
        "runtime loop first-service reload diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_COUNTDOWN_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_COUNTDOWN_HALFWORD_ADDRESS),
        "runtime loop first-service countdown diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS),
        "mode-two current mask diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_PRESSED_MASK_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_PRESSED_MASK_HALFWORD_ADDRESS),
        "mode-two pressed mask diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_RELEASED_MASK_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_RELEASED_MASK_HALFWORD_ADDRESS),
        "mode-two released mask diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_MASK_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_MASK_HALFWORD_ADDRESS),
        "mode-two repeat mask diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_DELAY_BYTE_ADDRESS)
            .unwrap(),
        "mode-two repeat delay diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_REPEAT_INTERVAL_BYTE_ADDRESS)
            .unwrap(),
        "mode-two repeat interval diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP0_REPEAT_COUNTDOWN_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP0_REPEAT_COUNTDOWN_BYTE_ADDRESS)
            .unwrap(),
        "mode-two group0 repeat countdown diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP1_REPEAT_COUNTDOWN_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP1_REPEAT_COUNTDOWN_BYTE_ADDRESS)
            .unwrap(),
        "mode-two group1 repeat countdown diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP2_REPEAT_COUNTDOWN_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP2_REPEAT_COUNTDOWN_BYTE_ADDRESS)
            .unwrap(),
        "mode-two group2 repeat countdown diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP3_REPEAT_COUNTDOWN_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_MODE_TWO_INPUT_GROUP3_REPEAT_COUNTDOWN_BYTE_ADDRESS)
            .unwrap(),
        "mode-two group3 repeat countdown diverged {comparison_context}"
    );
    assert_eq!(
        read_word(full_startup_entry_machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        read_word(restaged_loop_front_machine, OWNER_ROM_RUNTIME_TABLE_POINTER_SLOT_ADDRESS),
        "runtime table pointer diverged {comparison_context}"
    );
    assert_eq!(
        read_word(full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS),
        read_word(restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS),
        "runtime loop transfer table first word diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 4),
        "runtime loop transfer table second halfword diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_LOOP_TRANSFER_TABLE_ADDRESS + 6),
        "runtime loop transfer table third halfword diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_TRANSFORM_FLAGS_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_TRANSFORM_FLAGS_BYTE_ADDRESS)
            .unwrap(),
        "tail-final-service transform flags diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_BASE_MASK_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_BASE_MASK_HALFWORD_ADDRESS),
        "tail-final-service base mask diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_PENDING_MASK_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_PENDING_MASK_HALFWORD_ADDRESS),
        "tail-final-service pending mask diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(
            full_startup_entry_machine,
            OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_DESCRIPTOR_MASK_HALFWORD_ADDRESS
        ),
        read_halfword(
            restaged_loop_front_machine,
            OWNER_ROM_RUNTIME_TAIL_FINAL_SERVICE_DESCRIPTOR_MASK_HALFWORD_ADDRESS
        ),
        "tail-final-service descriptor mask diverged {comparison_context}"
    );
    assert_eq!(
        read_word(full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        read_word(restaged_loop_front_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        "shared-loop prepare head pointer diverged {comparison_context}"
    );
    assert_eq!(
        read_word(full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        read_word(restaged_loop_front_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        "shared-loop prepare current pointer diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        "shared-loop callback gate diverged {comparison_context}"
    );
    assert_eq!(
        read_word(full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        read_word(restaged_loop_front_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        "shared-loop callback stack pointer diverged {comparison_context}"
    );
    assert_eq!(
        read_word(
            full_startup_entry_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS
        ),
        read_word(
            restaged_loop_front_machine,
            OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS
        ),
        "shared-loop callback saved stack pointer diverged {comparison_context}"
    );
    assert_eq!(
        read_word(full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        read_word(restaged_loop_front_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_CONTEXT_POINTER_SLOT_ADDRESS),
        "shared-loop callback context pointer diverged {comparison_context}"
    );
    assert_eq!(
        read_word(full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        read_word(restaged_loop_front_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_POINTER_SLOT_ADDRESS),
        "shared-loop callback pointer diverged {comparison_context}"
    );
    assert_eq!(
        read_halfword(full_startup_entry_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS),
        read_halfword(restaged_loop_front_machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS),
        "shared-loop callback counter diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        restaged_loop_front_machine
            .memory_map
            .read_u8(OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS)
            .unwrap(),
        "startup status flag diverged {comparison_context}"
    );
}

pub(crate) fn assert_seeded_stop_request_machine_non_register_surfaces_match(
    full_startup_entry_machine: &super::GbaMachine,
    restaged_loop_front_machine: &super::GbaMachine,
    comparison_context: &str,
) {
    assert_seeded_stop_request_machine_non_register_surfaces_match_internal(
        full_startup_entry_machine,
        restaged_loop_front_machine,
        comparison_context,
        true,
        true,
    );
}

pub(crate) fn assert_seeded_stop_request_machine_non_register_surfaces_match_except_live_fetch_surface(
    full_startup_entry_machine: &super::GbaMachine,
    restaged_loop_front_machine: &super::GbaMachine,
    comparison_context: &str,
) {
    assert_seeded_stop_request_machine_non_register_surfaces_match_internal(
        full_startup_entry_machine,
        restaged_loop_front_machine,
        comparison_context,
        false,
        false,
    );
}

pub(super) fn assert_seeded_stop_request_machine_surfaces_match(
    full_startup_entry_machine: &super::GbaMachine,
    restaged_loop_front_machine: &super::GbaMachine,
    comparison_context: &str,
) {
    assert_seeded_stop_request_machine_non_register_surfaces_match(full_startup_entry_machine, restaged_loop_front_machine, comparison_context);
    assert_eq!(
        read_arm7tdmi_general_register_values(full_startup_entry_machine),
        read_arm7tdmi_general_register_values(restaged_loop_front_machine),
        "general registers diverged {comparison_context}"
    );
    assert_eq!(
        full_startup_entry_machine.arm7tdmi_register_file(),
        restaged_loop_front_machine.arm7tdmi_register_file(),
        "full ARM7TDMI register file diverged {comparison_context}"
    );
}

pub(super) fn assert_seeded_stop_request_machine_visible_register_surfaces_match(
    full_startup_entry_machine: &super::GbaMachine,
    restaged_loop_front_machine: &super::GbaMachine,
    comparison_context: &str,
) {
    assert_seeded_stop_request_machine_non_register_surfaces_match(full_startup_entry_machine, restaged_loop_front_machine, comparison_context);
    assert_eq!(
        read_arm7tdmi_general_register_values(full_startup_entry_machine),
        read_arm7tdmi_general_register_values(restaged_loop_front_machine),
        "general registers diverged {comparison_context}"
    );
}
