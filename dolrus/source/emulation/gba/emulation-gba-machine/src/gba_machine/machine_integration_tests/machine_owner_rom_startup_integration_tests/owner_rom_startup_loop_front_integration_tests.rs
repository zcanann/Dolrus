use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmPrivilegeMode};
use emulation_gba_interrupts::GbaInterruptKind;

use super::super::super::{GbaMachine, arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState};
use super::super::machine_test_support::{assert_no_pending_dma, read_halfword, read_word, write_halfword};
use super::owner_rom_startup_addresses::{
    OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, OWNER_ROM_IO_DMA0_CONTROL_HALFWORD_ADDRESS, OWNER_ROM_IO_DMA1_CONTROL_HALFWORD_ADDRESS,
    OWNER_ROM_IO_DMA2_CONTROL_HALFWORD_ADDRESS, OWNER_ROM_IO_DMA3_CONTROL_HALFWORD_ADDRESS, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, OWNER_ROM_IO_IF_HALFWORD_ADDRESS,
    OWNER_ROM_IO_IME_HALFWORD_ADDRESS, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS,
    OWNER_ROM_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_HALFWORD_ADDRESS, OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS,
    OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_COUNTDOWN_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_OUTPUT_FLAG_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_RELOAD_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_STATE_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_FIRST_SERVICE_TRIGGER_MASK_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_ACCUMULATOR_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_DELTA_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_LIMIT_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_TARGET_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE0_TICK_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_ACCUMULATOR_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_DELTA_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_LIMIT_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_SHADOW_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_TARGET_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE1_TICK_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_ACCUMULATOR_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_DELTA_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_LIMIT_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_SHADOW_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TARGET_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE2_TICK_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_ACCUMULATOR_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_DELTA_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_LIMIT_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_TARGET_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE3_TICK_BYTE_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_ACCUMULATOR_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_DELTA_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_LIMIT_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_TARGET_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_LOOP_SECOND_SERVICE_PHASE4_TICK_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_PRESSED_MASK_HALFWORD_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS,
    OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS,
    OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS,
    OWNER_ROM_STARTUP_SHARED_LOOP_ENTRY_ADDRESS, OWNER_ROM_STARTUP_STATUS_FLAG_ADDRESS,
};
use super::owner_rom_startup_loop_test_support::{
    OwnerRomSecondServiceLaneTransitionCase, assert_owner_rom_second_service_lane_transition, build_initialized_owner_rom_startup_loop_front_machine,
    build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers, seed_owner_rom_shared_loop_callback_surface,
    seed_owner_rom_shared_loop_prepare_callback_node,
};
use super::owner_rom_startup_machine_state_support::{
    stage_owner_rom_no_bios_irq_handler_callback_thunk, step_machine_until_current_instruction_address,
    step_machine_until_current_instruction_address_with_machine_steps,
};

fn assert_owner_rom_no_bios_irq_handler_window_is_cleared(machine: &GbaMachine) {
    let actual_window_words = (0..8usize)
        .map(|window_word_index| read_word(machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + (window_word_index as u32 * 4)))
        .collect::<Vec<_>>();

    assert_eq!(actual_window_words, vec![0x0000_0000; 8]);
}

#[test]
fn owner_rom_startup_loop_front_reaches_first_post_loop_helper_boundary() {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, false, false, false);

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
fn owner_rom_startup_loop_front_executes_the_real_shared_loop_prepare_and_callback_helpers_before_reaching_the_post_helper_boundary() {
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS: u32 = 0x0300_1200;
    const OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS: u32 = 0x0300_1240;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER: u32 = 0x0200_3F00;
    const OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE: u8 = 0x00;
    const OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_ADDRESS: u32 = OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS + 0x0000_0004;

    let mut machine = build_initialized_owner_rom_startup_loop_front_machine_with_real_shared_loop_helpers(false, false, false, false);

    seed_owner_rom_shared_loop_prepare_callback_node(
        &mut machine,
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS,
        OWNER_ROM_SHARED_LOOP_PREPARE_DESCRIPTOR_ADDRESS,
    );
    seed_owner_rom_shared_loop_callback_surface(
        &mut machine,
        OWNER_ROM_STARTUP_LOOP_FIRST_SERVICE_STUB_ADDRESS | 1,
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER,
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE,
    );

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_startup_loop_front_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_HEAD_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_PREPARE_CURRENT_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_PREPARE_NODE_ADDRESS
    );
    assert_eq!(read_word(&machine, OWNER_ROM_SHARED_LOOP_PREPARE_NODE_CALLBACK_COUNT_WORD_ADDRESS), 0x0000_0001);
    assert_eq!(read_halfword(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_COUNTER_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_STACK_POINTER_SLOT_ADDRESS),
        OWNER_ROM_SHARED_LOOP_CALLBACK_ALTERNATE_STACK_POINTER
    );
    assert_ne!(
        read_word(&machine, OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_SAVED_STACK_POINTER_SLOT_ADDRESS),
        0x0000_0000
    );
    assert_eq!(
        machine
            .memory_map
            .read_u8(OWNER_ROM_RUNTIME_SHARED_LOOP_CALLBACK_GATE_BYTE_ADDRESS)
            .unwrap(),
        OWNER_ROM_SHARED_LOOP_CALLBACK_GATE_CLOSED_BYTE
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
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
fn owner_rom_startup_loop_first_service_helper_executes_real_countdown_transition_inside_loop_front() {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(true, false, false, false);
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
fn owner_rom_startup_loop_optional_service_executes_real_dma_control_masking_inside_loop_front() {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, false, true, false);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0x08)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x000F);
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_PRESSED_MASK_HALFWORD_ADDRESS, 0x0001);
    write_halfword(&mut machine, OWNER_ROM_IO_DMA0_CONTROL_HALFWORD_ADDRESS, 0xFFFF);
    write_halfword(&mut machine, OWNER_ROM_IO_DMA1_CONTROL_HALFWORD_ADDRESS, 0xFFFF);
    write_halfword(&mut machine, OWNER_ROM_IO_DMA2_CONTROL_HALFWORD_ADDRESS, 0xFFFF);
    write_halfword(&mut machine, OWNER_ROM_IO_DMA3_CONTROL_HALFWORD_ADDRESS, 0xFFFF);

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
            .read_u8(OWNER_ROM_RUNTIME_LOOP_GATE_BYTE_ADDRESS)
            .unwrap(),
        0x01
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_DMA0_CONTROL_HALFWORD_ADDRESS), 0x45E0);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_DMA1_CONTROL_HALFWORD_ADDRESS), 0x45E0);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_DMA2_CONTROL_HALFWORD_ADDRESS), 0x45E0);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_DMA3_CONTROL_HALFWORD_ADDRESS), 0x45E0);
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
fn owner_rom_startup_loop_flag_service_executes_real_stop_setup_inside_loop_front() {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, false, false, true);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0x70)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0000);
    write_halfword(&mut machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, 0xABCD);
    write_halfword(&mut machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, 0x1111);
    write_halfword(&mut machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, 0x2222);
    write_halfword(&mut machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, 0x0000);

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

#[test]
fn owner_rom_startup_loop_flag_service_resumes_through_real_sound_bias_restore_after_stop_wake_countdown_cancels() {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, false, false, true);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0x70)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0000);
    write_halfword(&mut machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, 0xABCD);
    write_halfword(&mut machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, 0x1111);
    write_halfword(&mut machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, 0x2222);
    write_halfword(&mut machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, 0x0000);

    let reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(reached_flag_service_stop_boundary);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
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

    machine.request_game_pak_interrupt().unwrap();

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    write_halfword(&mut machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, 0x0000);

    let resumed_step_outcome = machine.step(1).unwrap();

    assert_eq!(resumed_step_outcome.executed_arm7tdmi_instruction_count(), 1);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144);

    assert!(reached_startup_loop_front_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS), 0x8304);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS), 0x2222);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS), 0x0200);
    assert!(
        machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        machine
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
fn owner_rom_startup_loop_flag_service_reaches_the_stop_boundary_with_the_no_bios_irq_handler_pointer_populated_but_the_iwram_handler_window_still_cleared() {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, false, false, true);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0x70)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0000);
    write_halfword(&mut machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, 0xABCD);
    write_halfword(&mut machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, 0x1111);
    write_halfword(&mut machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, 0x2222);
    write_halfword(&mut machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, 0x0000);

    let reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(reached_flag_service_stop_boundary);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );
    assert_eq!(
        read_word(&machine, OWNER_ROM_NO_BIOS_IRQ_HANDLER_POINTER_WORD_ADDRESS),
        OWNER_ROM_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
    );
    assert_owner_rom_no_bios_irq_handler_window_is_cleared(&machine);
    assert_no_pending_dma(&machine);
}

#[test]
fn owner_rom_startup_loop_flag_service_enters_the_no_bios_irq_entry_path_after_stop_wake_delivery() {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, false, false, true);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0x70)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0000);
    write_halfword(&mut machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, 0xABCD);
    write_halfword(&mut machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, 0x1111);
    write_halfword(&mut machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, 0x2222);
    write_halfword(&mut machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, 0x0000);

    let reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(reached_flag_service_stop_boundary);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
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

    machine.request_game_pak_interrupt().unwrap();

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    let irq_entry_step_outcome = machine.step(6).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    assert_eq!(machine.runtime_state().unwrap().current_instruction_address(), Some(0x0000_0018));
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0000_0020
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::Irq
    );
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_HALFWORD_ADDRESS) & GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask()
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
fn owner_rom_startup_loop_flag_service_reaches_the_loop_front_boundary_through_the_synthetic_no_bios_irq_return_when_the_iwram_handler_window_is_cleared() {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, false, false, true);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0x70)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0000);
    write_halfword(&mut machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, 0xABCD);
    write_halfword(&mut machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, 0x1111);
    write_halfword(&mut machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, 0x2222);
    write_halfword(&mut machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, 0x0000);

    let reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(reached_flag_service_stop_boundary);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );

    let _stop_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
    );

    machine.request_game_pak_interrupt().unwrap();

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    let irq_entry_step_outcome = machine.step(6).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    assert_owner_rom_no_bios_irq_handler_window_is_cleared(&machine);

    write_halfword(&mut machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address_with_machine_steps(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144, 1);

    assert!(reached_startup_loop_front_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_owner_rom_no_bios_irq_handler_window_is_cleared(&machine);
    assert_eq!(read_halfword(&machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS), 0xABCD);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS), 0x8304);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS), 0x2222);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS), 0x0200);
    assert!(
        machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        machine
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
fn owner_rom_startup_loop_flag_service_returns_from_the_staged_no_bios_irq_handler_back_into_owner_rom_resume_code() {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, false, false, true);
    stage_owner_rom_no_bios_irq_handler_callback_thunk(&mut machine);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0x70)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0000);
    write_halfword(&mut machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, 0xABCD);
    write_halfword(&mut machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, 0x1111);
    write_halfword(&mut machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, 0x2222);
    write_halfword(&mut machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, 0x0000);

    let reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(reached_flag_service_stop_boundary);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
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

    machine.request_game_pak_interrupt().unwrap();

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    let irq_entry_step_outcome = machine.step(6).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    assert_eq!(machine.runtime_state().unwrap().current_instruction_address(), Some(0x0000_0018));
    assert_eq!(
        read_halfword(&machine, OWNER_ROM_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_HALFWORD_ADDRESS) & GbaInterruptKind::GamePak.bit_mask(),
        GbaInterruptKind::GamePak.bit_mask()
    );

    write_halfword(&mut machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());

    let reached_flag_service_resume_boundary =
        step_machine_until_current_instruction_address_with_machine_steps(&mut machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2, 262_144, 1);

    assert!(reached_flag_service_resume_boundary);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        ArmPrivilegeMode::System
    );
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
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
fn owner_rom_startup_loop_flag_service_reaches_the_loop_front_boundary_after_the_staged_no_bios_irq_handler_returns() {
    let mut machine = build_initialized_owner_rom_startup_loop_front_machine(false, false, false, true);
    stage_owner_rom_no_bios_irq_handler_callback_thunk(&mut machine);
    machine
        .memory_map
        .write_u8(OWNER_ROM_RUNTIME_HARDWARE_FLAG_BYTE_ADDRESS, 0x70)
        .unwrap();
    write_halfword(&mut machine, OWNER_ROM_RUNTIME_MODE_TWO_INPUT_CURRENT_MASK_HALFWORD_ADDRESS, 0x0000);
    write_halfword(&mut machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS, 0xABCD);
    write_halfword(&mut machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS, 0x1111);
    write_halfword(&mut machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS, 0x2222);
    write_halfword(&mut machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS, 0x0000);

    let reached_flag_service_stop_boundary =
        step_machine_until_current_instruction_address(&mut machine, OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS, 262_144);

    assert!(reached_flag_service_stop_boundary);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS)
    );

    let _stop_instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FLAG_SERVICE_STOP_ADDRESS + 2)
    );

    machine.request_game_pak_interrupt().unwrap();

    let delayed_stop_step_outcome = machine.step(1).unwrap();

    assert_eq!(delayed_stop_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(6));

    let irq_entry_step_outcome = machine.step(6).unwrap();

    assert_eq!(irq_entry_step_outcome.executed_arm7tdmi_instruction_count(), 0);
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, Some(7));
    write_halfword(&mut machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS, GbaInterruptKind::GamePak.bit_mask());

    let reached_startup_loop_front_block_end =
        step_machine_until_current_instruction_address_with_machine_steps(&mut machine, OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS, 262_144, 1);

    assert!(reached_startup_loop_front_block_end);
    assert_eq!(
        machine.runtime_state().unwrap().current_instruction_address(),
        Some(OWNER_ROM_STARTUP_LOOP_FRONT_BLOCK_END_ADDRESS)
    );
    assert_eq!(machine.arm7tdmi_low_power_state, None);
    assert_eq!(machine.arm7tdmi_irq_entry_delay_remaining_cycles, None);
    assert_eq!(read_halfword(&machine, OWNER_ROM_EWRAM_FLAG_SERVICE_BACKUP_HALFWORD_ADDRESS), 0xABCD);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_KEYCNT_HALFWORD_ADDRESS), 0x8304);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IE_HALFWORD_ADDRESS), 0x2222);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IF_HALFWORD_ADDRESS), 0x0000);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_IME_HALFWORD_ADDRESS), 0x0001);
    assert_eq!(read_halfword(&machine, OWNER_ROM_IO_SOUNDBIAS_HALFWORD_ADDRESS), 0x0200);
    assert!(
        machine
            .recent_hle_software_interrupt_state()
            .unwrap()
            .entries()
            .iter()
            .any(|entry| entry.software_interrupt_summary() == "SoundBias(level=0x00000000)")
    );
    assert!(
        machine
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
