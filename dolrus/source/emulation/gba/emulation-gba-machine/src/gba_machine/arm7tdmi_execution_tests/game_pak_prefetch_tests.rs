use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ArmExecutionMode};

use super::super::GbaMachine;
use super::execution_test_support::{
    build_arm_game_pak_branch_exchange_to_thumb_prefetch_test_machine, build_arm_game_pak_branch_prefetch_test_machine,
    build_arm_game_pak_branch_with_link_prefetch_test_machine, build_arm_game_pak_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_iwram_load_multiple_prefetch_test_machine, build_arm_game_pak_literal_load_test_machine,
    build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine, build_arm_game_pak_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_multiply_prefetch_test_machine, build_arm_game_pak_prefetch_test_machine,
    build_arm_game_pak_register_move_program_counter_prefetch_test_machine, build_arm_game_pak_register_shift_prefetch_test_machine,
    build_arm_game_pak_signed_byte_load_program_counter_prefetch_test_machine, build_arm_game_pak_signed_halfword_load_program_counter_prefetch_test_machine,
    build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine, build_thumb_game_pak_branch_exchange_to_arm_prefetch_test_machine,
    build_thumb_game_pak_branch_prefetch_test_machine, build_thumb_game_pak_branch_with_link_prefetch_test_machine,
    build_thumb_game_pak_high_register_move_program_counter_prefetch_test_machine, build_thumb_game_pak_iwram_load_multiple_prefetch_test_machine,
    build_thumb_game_pak_literal_load_test_machine, build_thumb_game_pak_pop_program_counter_prefetch_test_machine, build_thumb_game_pak_prefetch_test_machine,
    execute_instruction_cycle_counts,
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
fn arm_game_pak_prefetch_does_not_carry_across_single_data_transfer_program_counter_control_transfer() {
    let mut baseline_machine = build_arm_game_pak_load_program_counter_prefetch_test_machine(0x0404);
    let baseline_load_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_load_step.opcode_bits(), 0xE590_F000);
    assert_eq!(baseline_load_step.cycle_count(), 22);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        0x0800_0028
    );
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(baseline_target_step.cycle_count(), 6);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );

    let mut prefetched_machine = build_arm_game_pak_load_program_counter_prefetch_test_machine(0x4404);
    let prefetched_load_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_load_step.opcode_bits(), 0xE590_F000);
    assert_eq!(prefetched_load_step.cycle_count(), 21);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        0x0800_0028
    );
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(prefetched_target_step.cycle_count(), 6);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_halfword_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_halfword_load_program_counter_prefetch_test_machine(0x0404),
        build_arm_game_pak_halfword_load_program_counter_prefetch_test_machine(0x4404),
        0xE1D0_F0B0,
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_byte_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_signed_byte_load_program_counter_prefetch_test_machine(0x0404),
        build_arm_game_pak_signed_byte_load_program_counter_prefetch_test_machine(0x4404),
        0xE1D0_F0D0,
    );
}

#[test]
fn arm_game_pak_prefetch_reduces_signed_halfword_program_counter_load_fetch_before_a_bios_control_transfer_refill() {
    assert_arm_mode_three_program_counter_load_prefetch_behavior(
        build_arm_game_pak_signed_halfword_load_program_counter_prefetch_test_machine(0x0404),
        build_arm_game_pak_signed_halfword_load_program_counter_prefetch_test_machine(0x4404),
        0xE1D0_F0F0,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_load_multiple_program_counter_control_transfer() {
    let mut baseline_machine = build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(0x0404);
    let baseline_block_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_block_transfer_step.opcode_bits(), 0xE8B0_8002);
    assert_eq!(baseline_block_transfer_step.cycle_count(), 23);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xAAAA_0001
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(baseline_target_step.cycle_count(), 6);

    let mut prefetched_machine = build_arm_game_pak_load_multiple_program_counter_prefetch_test_machine(0x4404);
    let prefetched_block_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_block_transfer_step.opcode_bits(), 0xE8B0_8002);
    assert_eq!(prefetched_block_transfer_step.cycle_count(), 22);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xAAAA_0001
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(prefetched_target_step.cycle_count(), 6);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_special_load_multiple_program_counter_control_transfer_when_restoring_thumb_mode() {
    let mut baseline_machine = build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine(0x0404);
    let baseline_block_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_block_transfer_step.opcode_bits(), 0xE8D0_8002);
    assert_eq!(baseline_block_transfer_step.cycle_count(), 17);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xBBBB_0002
    );
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2207);
    assert_eq!(baseline_target_step.cycle_count(), 3);

    let mut prefetched_machine = build_arm_game_pak_special_load_multiple_program_counter_prefetch_test_machine(0x4404);
    let prefetched_block_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_block_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_block_transfer_step.opcode_bits(), 0xE8D0_8002);
    assert_eq!(prefetched_block_transfer_step.cycle_count(), 16);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xBBBB_0002
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2207);
    assert_eq!(prefetched_target_step.cycle_count(), 3);
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_branch_immediate_control_transfer() {
    let mut baseline_machine = build_arm_game_pak_branch_prefetch_test_machine(0x0404);
    let baseline_prefetch_source_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_branch_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_prefetch_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_prefetch_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(baseline_prefetch_source_step.cycle_count(), 14);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_branch_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_branch_step.instruction_address(), 0x0800_0004);
    assert_eq!(baseline_branch_step.opcode_bits(), 0xEA00_0005);
    assert_eq!(baseline_branch_step.cycle_count(), 19);
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(baseline_target_step.cycle_count(), 6);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        4
    );

    let mut prefetched_machine = build_arm_game_pak_branch_prefetch_test_machine(0x4404);
    let prefetched_prefetch_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_branch_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_prefetch_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_prefetch_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(prefetched_prefetch_source_step.cycle_count(), 13);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_branch_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_branch_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_branch_step.opcode_bits(), 0xEA00_0005);
    assert_eq!(prefetched_branch_step.cycle_count(), 14);
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(prefetched_target_step.cycle_count(), 6);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        4
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_branch_with_link_control_transfer() {
    let mut baseline_machine = build_arm_game_pak_branch_with_link_prefetch_test_machine(0x0404);
    let baseline_prefetch_source_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_branch_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_prefetch_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_prefetch_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(baseline_prefetch_source_step.cycle_count(), 14);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_branch_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_branch_step.instruction_address(), 0x0800_0004);
    assert_eq!(baseline_branch_step.opcode_bits(), 0xEB00_0005);
    assert_eq!(baseline_branch_step.cycle_count(), 19);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0008
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(baseline_target_step.cycle_count(), 6);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        5
    );

    let mut prefetched_machine = build_arm_game_pak_branch_with_link_prefetch_test_machine(0x4404);
    let prefetched_prefetch_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_branch_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_prefetch_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_prefetch_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(prefetched_prefetch_source_step.cycle_count(), 13);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_branch_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_branch_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_branch_step.opcode_bits(), 0xEB00_0005);
    assert_eq!(prefetched_branch_step.cycle_count(), 14);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0008
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(prefetched_target_step.cycle_count(), 6);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        5
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_register_move_program_counter_control_transfer() {
    let mut baseline_machine = build_arm_game_pak_register_move_program_counter_prefetch_test_machine(0x0404);
    let baseline_prefetch_source_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_control_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_prefetch_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_prefetch_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(baseline_prefetch_source_step.cycle_count(), 14);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_control_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_control_transfer_step.instruction_address(), 0x0800_0004);
    assert_eq!(baseline_control_transfer_step.opcode_bits(), 0xE1A0_F002);
    assert_eq!(baseline_control_transfer_step.cycle_count(), 19);
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_6006);
    assert_eq!(baseline_target_step.cycle_count(), 6);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        6
    );

    let mut prefetched_machine = build_arm_game_pak_register_move_program_counter_prefetch_test_machine(0x4404);
    let prefetched_prefetch_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_control_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_prefetch_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_prefetch_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(prefetched_prefetch_source_step.cycle_count(), 13);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_control_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_control_transfer_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_control_transfer_step.opcode_bits(), 0xE1A0_F002);
    assert_eq!(prefetched_control_transfer_step.cycle_count(), 14);
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_6006);
    assert_eq!(prefetched_target_step.cycle_count(), 6);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        6
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_branch_exchange_control_transfer_when_switching_to_thumb_mode() {
    let mut baseline_machine = build_arm_game_pak_branch_exchange_to_thumb_prefetch_test_machine(0x0404);
    let baseline_prefetch_source_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_branch_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_prefetch_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_prefetch_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(baseline_prefetch_source_step.cycle_count(), 14);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_branch_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_branch_step.instruction_address(), 0x0800_0004);
    assert_eq!(baseline_branch_step.opcode_bits(), 0xE12F_FF13);
    assert_eq!(baseline_branch_step.cycle_count(), 13);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2505);
    assert_eq!(baseline_target_step.cycle_count(), 3);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        5
    );

    let mut prefetched_machine = build_arm_game_pak_branch_exchange_to_thumb_prefetch_test_machine(0x4404);
    let prefetched_prefetch_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_branch_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_prefetch_source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_prefetch_source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(prefetched_prefetch_source_step.cycle_count(), 13);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_branch_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_branch_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_branch_step.opcode_bits(), 0xE12F_FF13);
    assert_eq!(prefetched_branch_step.cycle_count(), 8);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2505);
    assert_eq!(prefetched_target_step.cycle_count(), 3);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        5
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_unconditional_branch_control_transfer() {
    let mut baseline_machine = build_thumb_game_pak_branch_prefetch_test_machine(0x0404);
    let baseline_prefetch_source_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_branch_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_prefetch_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_prefetch_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(baseline_prefetch_source_step.cycle_count(), 11);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_branch_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_branch_step.instruction_address(), 0x0800_0002);
    assert_eq!(baseline_branch_step.opcode_bits(), 0x0000_E00D);
    assert_eq!(baseline_branch_step.cycle_count(), 10);
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2505);
    assert_eq!(baseline_target_step.cycle_count(), 3);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        5
    );

    let mut prefetched_machine = build_thumb_game_pak_branch_prefetch_test_machine(0x4404);
    let prefetched_prefetch_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_branch_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_prefetch_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_prefetch_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(prefetched_prefetch_source_step.cycle_count(), 10);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_branch_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_branch_step.instruction_address(), 0x0800_0002);
    assert_eq!(prefetched_branch_step.opcode_bits(), 0x0000_E00D);
    assert_eq!(prefetched_branch_step.cycle_count(), 8);
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2505);
    assert_eq!(prefetched_target_step.cycle_count(), 3);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(5)
            .unwrap(),
        5
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_branch_with_link_control_transfer() {
    let mut baseline_machine = build_thumb_game_pak_branch_with_link_prefetch_test_machine(0x0404);
    let baseline_prefetch_source_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_branch_prefix_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_prefetch_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_prefetch_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(baseline_prefetch_source_step.cycle_count(), 11);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_branch_prefix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_branch_prefix_step.instruction_address(), 0x0800_0002);
    assert_eq!(baseline_branch_prefix_step.opcode_bits(), 0x0000_F000);
    assert_eq!(baseline_branch_prefix_step.cycle_count(), 3);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0006
    );
    let baseline_branch_suffix_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(baseline_branch_suffix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_branch_suffix_step.instruction_address(), 0x0800_0004);
    assert_eq!(baseline_branch_suffix_step.opcode_bits(), 0x0000_F80D);
    assert_eq!(baseline_branch_suffix_step.cycle_count(), 10);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0007
    );
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2606);
    assert_eq!(baseline_target_step.cycle_count(), 3);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        6
    );

    let mut prefetched_machine = build_thumb_game_pak_branch_with_link_prefetch_test_machine(0x4404);
    let prefetched_prefetch_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_branch_prefix_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_prefetch_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_prefetch_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(prefetched_prefetch_source_step.cycle_count(), 10);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_branch_prefix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_branch_prefix_step.instruction_address(), 0x0800_0002);
    assert_eq!(prefetched_branch_prefix_step.opcode_bits(), 0x0000_F000);
    assert_eq!(prefetched_branch_prefix_step.cycle_count(), 1);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0006
    );
    let prefetched_branch_suffix_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(prefetched_branch_suffix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_branch_suffix_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_branch_suffix_step.opcode_bits(), 0x0000_F80D);
    assert_eq!(prefetched_branch_suffix_step.cycle_count(), 8);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0007
    );
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2606);
    assert_eq!(prefetched_target_step.cycle_count(), 3);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        6
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_high_register_move_program_counter_control_transfer() {
    let mut baseline_machine = build_thumb_game_pak_high_register_move_program_counter_prefetch_test_machine(0x0404);
    let baseline_prefetch_source_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_control_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_prefetch_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_prefetch_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(baseline_prefetch_source_step.cycle_count(), 11);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_control_transfer_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_control_transfer_step.instruction_address(), 0x0800_0002);
    assert_eq!(baseline_control_transfer_step.opcode_bits(), 0x0000_46C7);
    assert_eq!(baseline_control_transfer_step.cycle_count(), 10);
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2606);
    assert_eq!(baseline_target_step.cycle_count(), 3);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        6
    );

    let mut prefetched_machine = build_thumb_game_pak_high_register_move_program_counter_prefetch_test_machine(0x4404);
    let prefetched_prefetch_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_control_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_prefetch_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_prefetch_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(prefetched_prefetch_source_step.cycle_count(), 10);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_control_transfer_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_control_transfer_step.instruction_address(), 0x0800_0002);
    assert_eq!(prefetched_control_transfer_step.opcode_bits(), 0x0000_46C7);
    assert_eq!(prefetched_control_transfer_step.cycle_count(), 8);
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2606);
    assert_eq!(prefetched_target_step.cycle_count(), 3);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(6)
            .unwrap(),
        6
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_pop_program_counter_control_transfer() {
    let mut baseline_machine = build_thumb_game_pak_pop_program_counter_prefetch_test_machine(0x0404);
    let baseline_block_transfer_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_block_transfer_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_block_transfer_step.opcode_bits(), 0x0000_BD01);
    assert_eq!(baseline_block_transfer_step.cycle_count(), 14);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0x0000_2105);
    assert_eq!(baseline_target_step.cycle_count(), 3);

    let mut prefetched_machine = build_thumb_game_pak_pop_program_counter_prefetch_test_machine(0x4404);
    let prefetched_block_transfer_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_block_transfer_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_block_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_block_transfer_step.opcode_bits(), 0x0000_BD01);
    assert_eq!(prefetched_block_transfer_step.cycle_count(), 13);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(0)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0x0000_2105);
    assert_eq!(prefetched_target_step.cycle_count(), 3);
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_branch_exchange_control_transfer_when_switching_to_arm_mode() {
    let mut baseline_machine = build_thumb_game_pak_branch_exchange_to_arm_prefetch_test_machine(0x0404);
    let baseline_prefetch_source_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_branch_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_prefetch_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_prefetch_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(baseline_prefetch_source_step.cycle_count(), 11);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(baseline_branch_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(baseline_branch_step.instruction_address(), 0x0800_0002);
    assert_eq!(baseline_branch_step.opcode_bits(), 0x0000_4718);
    assert_eq!(baseline_branch_step.cycle_count(), 16);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(baseline_target_step.cycle_count(), 6);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        4
    );

    let mut prefetched_machine = build_thumb_game_pak_branch_exchange_to_arm_prefetch_test_machine(0x4404);
    let prefetched_prefetch_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_branch_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_prefetch_source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_prefetch_source_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_prefetch_source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(prefetched_prefetch_source_step.cycle_count(), 10);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(1)
            .unwrap(),
        0xCAFE_BABE
    );
    assert_eq!(prefetched_branch_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_branch_step.instruction_address(), 0x0800_0002);
    assert_eq!(prefetched_branch_step.opcode_bits(), 0x0000_4718);
    assert_eq!(prefetched_branch_step.cycle_count(), 14);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0800_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(prefetched_target_step.cycle_count(), 6);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(4)
            .unwrap(),
        4
    );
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

fn assert_arm_mode_three_program_counter_load_prefetch_behavior(
    mut baseline_machine: GbaMachine,
    mut prefetched_machine: GbaMachine,
    opcode_bits: u32,
) {
    let baseline_load_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(baseline_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(baseline_load_step.opcode_bits(), opcode_bits);
    assert_eq!(baseline_load_step.cycle_count(), 11);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        0x0000_0028
    );
    let baseline_target_step = baseline_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(baseline_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(baseline_target_step.instruction_address(), 0x0000_0020);
    assert_eq!(baseline_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(baseline_target_step.cycle_count(), 1);
    assert_eq!(
        baseline_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );

    let prefetched_load_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(prefetched_load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_load_step.instruction_address(), 0x0800_0000);
    assert_eq!(prefetched_load_step.opcode_bits(), opcode_bits);
    assert_eq!(prefetched_load_step.cycle_count(), 10);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        0x0000_0028
    );
    let prefetched_target_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    assert_eq!(prefetched_target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_target_step.instruction_address(), 0x0000_0020);
    assert_eq!(prefetched_target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(prefetched_target_step.cycle_count(), 1);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(3)
            .unwrap(),
        3
    );
}
