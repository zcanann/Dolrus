use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::super::super::super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_io_halfword, read_word, write_halfword};
use super::super::owner_rom_startup_addresses::{
    OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, OWNER_ROM_IO_IF_HALFWORD_ADDRESS,
    OWNER_ROM_IO_IME_HALFWORD_ADDRESS, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, OWNER_ROM_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_HALFWORD_ADDRESS,
    OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS, OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_COUNTER_ADDRESS, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_COUNTDOWN_HALFWORD_ADDRESS,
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
    OWNER_ROM_SHARED_STARTUP_LOOP_CALLBACK_RETURN_ADDRESS, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_ITERATION_RETURN_ADDRESS, OWNER_ROM_STARTUP_LOOP_MODE_TWO_RETURN_ADDRESS, OWNER_ROM_STARTUP_LOOP_TAIL_FINAL_SERVICE_RETURN_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_TAIL_PREPARE_RETURN_ADDRESS, OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::super::owner_rom_startup_machine_state_support::{
    stage_owner_rom_no_bios_irq_handler_callback_thunk, step_machine_until_current_instruction_address,
    step_machine_until_current_instruction_address_with_machine_steps,
};
use super::owner_rom_startup_path_stop_wake_test_support::{
    build_seeded_stop_request_machines_after_callback_return_suffix, read_arm7tdmi_general_register_values,
    restage_seeded_stop_request_current_loop_front_handoff,
};

fn build_seeded_stop_request_restaged_loop_front_handoff_machines() -> (super::GbaMachine, super::GbaMachine) {
    let (full_startup_entry_machine, mut restaged_loop_front_machine) = build_seeded_stop_request_machines_after_callback_return_suffix();

    restage_seeded_stop_request_current_loop_front_handoff(&mut restaged_loop_front_machine);
    super::reload_owner_rom_startup_entry_machine_cartridge_with_real_flag_service_bytes_and_live_loop_front_bytes(&mut restaged_loop_front_machine);

    (full_startup_entry_machine, restaged_loop_front_machine)
}

fn assert_seeded_stop_request_machine_non_register_surfaces_match(
    full_startup_entry_machine: &super::GbaMachine,
    restaged_loop_front_machine: &super::GbaMachine,
    comparison_context: &str,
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

fn assert_seeded_stop_request_machine_surfaces_match(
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
