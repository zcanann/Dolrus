use emulation_arm_core::ArmExecutionMode;

use super::execution_test_support::{
    build_arm_game_pak_condition_failed_branch_prefetch_test_machine, build_arm_game_pak_condition_failed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
    build_arm_game_pak_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
    build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
    build_arm_game_pak_iwram_load_multiple_prefetch_test_machine, build_arm_game_pak_literal_load_test_machine,
    build_arm_game_pak_multiply_prefetch_test_machine, build_arm_game_pak_prefetch_test_machine, build_arm_game_pak_register_shift_prefetch_test_machine,
    build_thumb_game_pak_condition_failed_branch_prefetch_test_machine, build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine,
    build_thumb_game_pak_literal_load_test_machine, build_thumb_game_pak_prefetch_test_machine, execute_instruction_cycle_counts,
};
use super::game_pak_prefetch_test_support::{
    RegisterExpectation, assert_arm_condition_failed_program_counter_data_processing_prefetch_behavior,
    assert_arm_condition_failed_program_counter_load_prefetch_behavior,
    assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior,
    assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior, assert_register_expectation,
};

#[test]
fn game_pak_prefetch_can_cover_multiple_future_arm_fetches_after_a_non_rom_load() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [13, 4, 4]);
    assert_eq!(prefetched_cycle_counts, [11, 1, 1]);
}

#[test]
fn game_pak_prefetch_can_cover_multiple_future_thumb_fetches_after_a_non_rom_load() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_game_pak_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_game_pak_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [11, 2, 2, 2]);
    assert_eq!(prefetched_cycle_counts, [9, 1, 1, 1]);
}

#[test]
fn arm_game_pak_literal_loads_pay_the_rom_fetch_penalty_after_the_data_access() {
    let non_rom_cycle_counts = execute_instruction_cycle_counts::<2>(build_arm_game_pak_prefetch_test_machine(0x0414));
    let rom_literal_cycle_counts = execute_instruction_cycle_counts::<2>(build_arm_game_pak_literal_load_test_machine(0x0414));

    assert_eq!(non_rom_cycle_counts, [13, 4]);
    assert_eq!(rom_literal_cycle_counts, [15, 4]);
}

#[test]
fn thumb_game_pak_literal_loads_pay_the_rom_fetch_penalty_after_the_data_access() {
    let non_rom_cycle_counts = execute_instruction_cycle_counts::<2>(build_thumb_game_pak_prefetch_test_machine(0x0414));
    let rom_literal_cycle_counts = execute_instruction_cycle_counts::<2>(build_thumb_game_pak_literal_load_test_machine(0x0414));

    assert_eq!(non_rom_cycle_counts, [11, 2]);
    assert_eq!(rom_literal_cycle_counts, [13, 2]);
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_branch_and_accelerates_the_fallthrough_fetches() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_game_pak_condition_failed_branch_prefetch_test_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_game_pak_condition_failed_branch_prefetch_test_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [14, 6, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [13, 1, 3, 6]);

    let mut prefetched_machine = build_arm_game_pak_condition_failed_branch_prefetch_test_machine(0x4404);
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_branch_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_first_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_second_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(prefetched_source_step.cycle_count(), 13);
    assert_register_expectation(
        &prefetched_machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    assert_eq!(prefetched_branch_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_branch_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_branch_step.opcode_bits(), 0x1A00_0005);
    assert_eq!(prefetched_branch_step.cycle_count(), 1);
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );

    assert_eq!(prefetched_first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_first_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(prefetched_first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(prefetched_first_fallthrough_step.cycle_count(), 3);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 4, value: 4 });

    assert_eq!(prefetched_second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_second_fallthrough_step.instruction_address(), 0x0800_000C);
    assert_eq!(prefetched_second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(prefetched_second_fallthrough_step.cycle_count(), 6);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 5, value: 5 });
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_register_move_program_counter_write_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_condition_failed_register_move_program_counter_prefetch_test_machine,
        0x11A0_F002,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_immediate_program_counter_write_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_condition_failed_immediate_program_counter_prefetch_test_machine,
        0x128F_F014,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_status_restoring_register_move_program_counter_write_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_condition_failed_status_restoring_register_move_program_counter_prefetch_test_machine,
        0x11B0_F002,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_status_restoring_immediate_program_counter_write_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
        build_arm_game_pak_condition_failed_status_restoring_immediate_program_counter_prefetch_test_machine,
        0x13B0_F021,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_single_data_transfer_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_load_program_counter_prefetch_test_machine,
        0x1592_F000,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_single_data_transfer_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_load_program_counter_writeback_prefetch_test_machine,
        0x15B2_F004,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_halfword_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0B0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_halfword_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0B4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_byte_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_byte_load_program_counter_prefetch_test_machine,
        0x11D2_F0D0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_byte_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_byte_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0D4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_halfword_program_counter_load_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_prefetch_test_machine,
        0x11D2_F0F0,
        None,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_signed_halfword_program_counter_load_with_writeback_without_updating_the_base_register() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_signed_halfword_load_program_counter_writeback_prefetch_test_machine,
        0x11F2_F0F4,
        Some(RegisterExpectation {
            register_index: 2,
            value: 0x0300_0100,
        }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_load_multiple_program_counter_write_without_loading_registers() {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_load_multiple_program_counter_prefetch_test_machine,
        0x18B2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_status_restoring_load_multiple_program_counter_write_without_restoring_spsr() {
    assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
        build_arm_game_pak_condition_failed_special_load_multiple_program_counter_prefetch_test_machine,
        0x18D2_8008,
        Some(RegisterExpectation { register_index: 3, value: 0 }),
    );
}

#[test]
fn thumb_game_pak_prefetch_survives_a_condition_failed_branch_and_accelerates_the_fallthrough_fetches() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_game_pak_condition_failed_branch_prefetch_test_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_game_pak_condition_failed_branch_prefetch_test_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [11, 3, 3, 3]);
    assert_eq!(prefetched_cycle_counts, [10, 1, 1, 1]);

    let mut prefetched_machine = build_thumb_game_pak_condition_failed_branch_prefetch_test_machine(0x4404);
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_branch_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(prefetched_source_step.cycle_count(), 10);
    assert_register_expectation(
        &prefetched_machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    assert_eq!(prefetched_branch_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_branch_step.instruction_address(), 0x0800_0002);
    assert_eq!(prefetched_branch_step.opcode_bits(), 0x0000_D10D);
    assert_eq!(prefetched_branch_step.cycle_count(), 1);
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );

    let prefetched_first_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_second_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_first_fallthrough_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_first_fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_first_fallthrough_step.opcode_bits(), 0x0000_2505);
    assert_eq!(prefetched_first_fallthrough_step.cycle_count(), 1);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 5, value: 5 });

    assert_eq!(prefetched_second_fallthrough_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_second_fallthrough_step.instruction_address(), 0x0800_0006);
    assert_eq!(prefetched_second_fallthrough_step.opcode_bits(), 0x0000_2606);
    assert_eq!(prefetched_second_fallthrough_step.cycle_count(), 1);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 6, value: 6 });
}

#[test]
fn arm_game_pak_prefetch_banks_future_fetches_from_the_corrected_iwram_load_multiple_body() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_iwram_load_multiple_prefetch_test_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_iwram_load_multiple_prefetch_test_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [10, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [9, 3, 6]);
}

#[test]
fn thumb_game_pak_prefetch_banks_future_fetches_from_the_corrected_iwram_load_multiple_body() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<3>(build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<3>(build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [7, 3, 3]);
    assert_eq!(prefetched_cycle_counts, [6, 1, 3]);
}

#[test]
fn game_pak_prefetch_converts_the_current_arm_fetch_after_a_short_register_shift_wait() {
    let baseline_cycle_count = build_arm_game_pak_register_shift_prefetch_test_machine(0x0414)
        .execute_next_arm7tdmi_instruction()
        .unwrap()
        .cycle_count();
    let prefetched_cycle_count = build_arm_game_pak_register_shift_prefetch_test_machine(0x4414)
        .execute_next_arm7tdmi_instruction()
        .unwrap()
        .cycle_count();

    assert_eq!(baseline_cycle_count, 7);
    assert_eq!(prefetched_cycle_count, 5);
}

#[test]
fn game_pak_prefetch_partially_hides_the_following_arm_fetch_after_a_short_register_shift_wait() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<2>(build_arm_game_pak_register_shift_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<2>(build_arm_game_pak_register_shift_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [7, 4]);
    assert_eq!(prefetched_cycle_counts, [5, 2]);
}

#[test]
fn game_pak_prefetch_can_partially_hide_the_second_future_arm_fetch_after_a_rom_multiply_wait() {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_multiply_prefetch_test_machine(0x0414));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<3>(build_arm_game_pak_multiply_prefetch_test_machine(0x4414));

    assert_eq!(baseline_cycle_counts, [10, 4, 4]);
    assert_eq!(prefetched_cycle_counts, [8, 1, 2]);
}
