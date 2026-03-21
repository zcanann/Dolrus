use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::GbaMachine;

fn assert_prefetch_state_cleared(machine: &GbaMachine) {
    assert_eq!(machine.arm7tdmi_game_pak_prefetch_state, None);
}

pub(super) fn assert_arm_program_counter_load_control_transfer_refill(
    mut machine: GbaMachine,
    opcode_bits: u32,
    load_cycle_count: u32,
    expected_base_register_value: u32,
    target_instruction_address: u32,
    target_cycle_count: u32,
) {
    let load_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(load_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(load_step.instruction_address(), 0x0800_0000);
    assert_eq!(load_step.opcode_bits(), opcode_bits);
    assert_eq!(load_step.cycle_count(), load_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().read_register(0).unwrap(), expected_base_register_value);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        target_instruction_address + 8
    );
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), target_instruction_address);
    assert_eq!(target_step.opcode_bits(), 0xE3A0_3003);
    assert_eq!(target_step.cycle_count(), target_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().read_register(3).unwrap(), 3);
}

pub(super) fn assert_block_transfer_program_counter_control_transfer_refill(
    mut machine: GbaMachine,
    instruction_execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    control_transfer_cycle_count: u32,
    post_control_transfer_execution_mode: ArmExecutionMode,
    post_control_transfer_register_expectations: &[(usize, u32)],
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_index: usize,
    target_register_value: u32,
) {
    let expected_post_control_transfer_program_counter = target_instruction_address
        + match post_control_transfer_execution_mode {
            ArmExecutionMode::Arm => 8,
            ArmExecutionMode::Thumb => 4,
        };
    let expected_restored_program_status_register = expected_status_restoring_block_transfer_program_status_register(
        &machine,
        instruction_execution_mode,
        post_control_transfer_execution_mode,
        target_register_index,
    );
    let block_transfer_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(block_transfer_step.execution_mode(), instruction_execution_mode);
    assert_eq!(block_transfer_step.instruction_address(), instruction_address);
    assert_eq!(block_transfer_step.opcode_bits(), opcode_bits);
    assert_eq!(block_transfer_step.cycle_count(), control_transfer_cycle_count);
    if let Some(expected_program_status_register) = expected_restored_program_status_register {
        assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
        assert!(
            machine
                .arm7tdmi_register_file()
                .saved_program_status_register()
                .is_err()
        );
    } else {
        assert_eq!(
            machine
                .arm7tdmi_register_file()
                .program_status_register()
                .execution_mode(),
            post_control_transfer_execution_mode
        );
    }
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_control_transfer_program_counter
    );
    assert_register_expectations(&machine, post_control_transfer_register_expectations);
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), post_control_transfer_execution_mode);
    assert_eq!(target_step.instruction_address(), target_instruction_address);
    assert_eq!(target_step.opcode_bits(), target_opcode_bits);
    assert_eq!(target_step.cycle_count(), target_cycle_count);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(target_register_index)
            .unwrap(),
        target_register_value
    );
}

fn expected_status_restoring_block_transfer_program_status_register(
    machine: &GbaMachine,
    instruction_execution_mode: ArmExecutionMode,
    post_control_transfer_execution_mode: ArmExecutionMode,
    target_register_index: usize,
) -> Option<emulation_arm_core::ArmProgramStatusRegister> {
    if instruction_execution_mode == ArmExecutionMode::Arm && post_control_transfer_execution_mode == ArmExecutionMode::Thumb && target_register_index == 2 {
        Some(
            machine
                .arm7tdmi_register_file()
                .saved_program_status_register()
                .unwrap(),
        )
    } else {
        None
    }
}

pub(super) fn assert_arm_status_restoring_program_counter_control_transfer_refill(
    mut machine: GbaMachine,
    opcode_bits: u32,
    control_transfer_cycle_count: u32,
    target_instruction_address: u32,
    target_cycle_count: u32,
) {
    let expected_program_status_register = machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let control_transfer_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(control_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(control_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(control_transfer_step.opcode_bits(), opcode_bits);
    assert_eq!(control_transfer_step.cycle_count(), control_transfer_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        target_instruction_address + 4
    );
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(target_step.instruction_address(), target_instruction_address);
    assert_eq!(target_step.opcode_bits(), 0x0000_2505);
    assert_eq!(target_step.cycle_count(), target_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
}

pub(super) fn assert_arm_condition_failed_program_counter_write_fallthrough(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
    preserved_register_expectations: &[(usize, u32)],
) {
    let expected_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), instruction_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );
    assert_register_expectations(&machine, preserved_register_expectations);

    let first_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(first_fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(first_fallthrough_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_register_expectations(&machine, preserved_register_expectations);

    let second_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(second_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(second_fallthrough_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_register_expectations(&machine, preserved_register_expectations);
}

pub(super) fn assert_arm_condition_failed_program_counter_load_fallthrough(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
    preserved_register_expectations: &[(usize, u32)],
) {
    let expected_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), instruction_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );
    assert_register_expectations(&machine, preserved_register_expectations);

    let first_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(first_fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(first_fallthrough_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_register_expectations(&machine, preserved_register_expectations);

    let second_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(second_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(second_fallthrough_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_register_expectations(&machine, preserved_register_expectations);
}

pub(super) fn assert_arm_condition_failed_status_restoring_program_counter_write_fallthrough(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
) {
    let expected_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_saved_program_status_register = machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), instruction_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );

    let first_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(first_fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(first_fallthrough_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);

    let second_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(second_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(second_fallthrough_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
}

pub(super) fn assert_arm_condition_failed_status_restoring_program_counter_load_fallthrough(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
    preserved_register_expectations: &[(usize, u32)],
) {
    let expected_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_saved_program_status_register = machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), instruction_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_000C
    );
    assert_register_expectations(&machine, preserved_register_expectations);

    let first_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(first_fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(first_fallthrough_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
    assert_register_expectations(&machine, preserved_register_expectations);

    let second_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(second_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(second_fallthrough_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
    assert_register_expectations(&machine, preserved_register_expectations);
}

pub(super) fn assert_arm_single_control_transfer_refill(
    mut machine: GbaMachine,
    opcode_bits: u32,
    control_transfer_cycle_count: u32,
    expected_post_control_transfer_execution_mode: ArmExecutionMode,
    expected_post_control_transfer_program_counter: u32,
    expected_link_register_value: Option<u32>,
    target_execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_index: usize,
    target_register_value: u32,
) {
    let control_transfer_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(control_transfer_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(control_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(control_transfer_step.opcode_bits(), opcode_bits);
    assert_eq!(control_transfer_step.cycle_count(), control_transfer_cycle_count);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        expected_post_control_transfer_execution_mode
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_control_transfer_program_counter
    );
    if let Some(link_register_value) = expected_link_register_value {
        assert_eq!(machine.arm7tdmi_register_file().read_register(14).unwrap(), link_register_value);
    }
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), target_execution_mode);
    assert_eq!(target_step.instruction_address(), target_instruction_address);
    assert_eq!(target_step.opcode_bits(), target_opcode_bits);
    assert_eq!(target_step.cycle_count(), target_cycle_count);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(target_register_index)
            .unwrap(),
        target_register_value
    );
}

fn assert_register_expectations(
    machine: &GbaMachine,
    preserved_register_expectations: &[(usize, u32)],
) {
    for (register_index, expected_value) in preserved_register_expectations {
        assert_eq!(
            machine
                .arm7tdmi_register_file()
                .read_register(*register_index)
                .unwrap(),
            *expected_value
        );
    }
}

pub(super) fn assert_thumb_single_control_transfer_refill(
    mut machine: GbaMachine,
    opcode_bits: u32,
    control_transfer_cycle_count: u32,
    expected_post_control_transfer_execution_mode: ArmExecutionMode,
    expected_post_control_transfer_program_counter: u32,
    expected_link_register_value: Option<u32>,
    target_execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_index: usize,
    target_register_value: u32,
) {
    let control_transfer_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(control_transfer_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(control_transfer_step.instruction_address(), 0x0800_0000);
    assert_eq!(control_transfer_step.opcode_bits(), opcode_bits);
    assert_eq!(control_transfer_step.cycle_count(), control_transfer_cycle_count);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        expected_post_control_transfer_execution_mode
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_control_transfer_program_counter
    );
    if let Some(link_register_value) = expected_link_register_value {
        assert_eq!(machine.arm7tdmi_register_file().read_register(14).unwrap(), link_register_value);
    }
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), target_execution_mode);
    assert_eq!(target_step.instruction_address(), target_instruction_address);
    assert_eq!(target_step.opcode_bits(), target_opcode_bits);
    assert_eq!(target_step.cycle_count(), target_cycle_count);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(target_register_index)
            .unwrap(),
        target_register_value
    );
}

pub(super) fn assert_thumb_branch_with_link_control_transfer_refill(
    mut machine: GbaMachine,
    branch_prefix_opcode_bits: u32,
    branch_prefix_cycle_count: u32,
    branch_prefix_link_register_value: u32,
    branch_suffix_opcode_bits: u32,
    branch_suffix_cycle_count: u32,
    branch_suffix_link_register_value: u32,
    expected_post_control_transfer_execution_mode: ArmExecutionMode,
    expected_post_control_transfer_program_counter: u32,
    target_execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_index: usize,
    target_register_value: u32,
) {
    let branch_prefix_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_prefix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(branch_prefix_step.instruction_address(), 0x0800_0000);
    assert_eq!(branch_prefix_step.opcode_bits(), branch_prefix_opcode_bits);
    assert_eq!(branch_prefix_step.cycle_count(), branch_prefix_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().read_register(14).unwrap(), branch_prefix_link_register_value);

    let branch_suffix_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_suffix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(branch_suffix_step.instruction_address(), 0x0800_0002);
    assert_eq!(branch_suffix_step.opcode_bits(), branch_suffix_opcode_bits);
    assert_eq!(branch_suffix_step.cycle_count(), branch_suffix_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().read_register(14).unwrap(), branch_suffix_link_register_value);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        expected_post_control_transfer_execution_mode
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_control_transfer_program_counter
    );
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), target_execution_mode);
    assert_eq!(target_step.instruction_address(), target_instruction_address);
    assert_eq!(target_step.opcode_bits(), target_opcode_bits);
    assert_eq!(target_step.cycle_count(), target_cycle_count);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(target_register_index)
            .unwrap(),
        target_register_value
    );
}

pub(super) fn assert_thumb_condition_failed_branch_fallthrough(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
) {
    let expected_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), instruction_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0006
    );

    let first_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(first_fallthrough_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(first_fallthrough_step.instruction_address(), 0x0800_0002);
    assert_eq!(first_fallthrough_step.opcode_bits(), 0x0000_2505);
    assert_eq!(first_fallthrough_step.cycle_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(5).unwrap(), 5);

    let second_fallthrough_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(second_fallthrough_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(second_fallthrough_step.instruction_address(), 0x0800_0004);
    assert_eq!(second_fallthrough_step.opcode_bits(), 0x0000_2606);
    assert_eq!(second_fallthrough_step.cycle_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
}

pub(super) fn assert_thumb_condition_failed_branch_with_link_fallthrough(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
    expected_initial_link_register_value: u32,
) {
    let expected_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), instruction_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine.arm7tdmi_register_file().read_register(14).unwrap(),
        expected_initial_link_register_value
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0006
    );

    let branch_prefix_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_prefix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(branch_prefix_step.instruction_address(), 0x0800_0002);
    assert_eq!(branch_prefix_step.opcode_bits(), 0x0000_F000);
    assert_eq!(branch_prefix_step.cycle_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(14).unwrap(), 0x0800_0006);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);

    let branch_suffix_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_suffix_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(branch_suffix_step.instruction_address(), 0x0800_0004);
    assert_eq!(branch_suffix_step.opcode_bits(), 0x0000_F80D);
    assert_eq!(branch_suffix_step.cycle_count(), 8);
    assert_eq!(machine.arm7tdmi_register_file().read_register(14).unwrap(), 0x0800_0007);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0024
    );
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(target_step.instruction_address(), 0x0800_0020);
    assert_eq!(target_step.opcode_bits(), 0x0000_2606);
    assert_eq!(target_step.cycle_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
}

pub(super) fn assert_thumb_condition_failed_branch_exchange_fallthrough(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
) {
    let expected_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), instruction_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0006
    );

    let branch_exchange_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(branch_exchange_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(branch_exchange_step.instruction_address(), 0x0800_0002);
    assert_eq!(branch_exchange_step.opcode_bits(), 0x0000_4718);
    assert_eq!(branch_exchange_step.cycle_count(), 12);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Arm
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0028
    );
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), 0x0800_0020);
    assert_eq!(target_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(target_step.cycle_count(), 4);
    assert_eq!(machine.arm7tdmi_register_file().read_register(4).unwrap(), 4);
}

pub(super) fn assert_thumb_condition_failed_program_counter_write_fallthrough(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
    control_transfer_cycle_count: u32,
    preserved_register_expectations: &[(usize, u32)],
) {
    let expected_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), instruction_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0006
    );
    assert_register_expectations(&machine, preserved_register_expectations);

    let program_counter_write_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(program_counter_write_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(program_counter_write_step.instruction_address(), 0x0800_0002);
    assert_eq!(program_counter_write_step.opcode_bits(), 0x0000_46C7);
    assert_eq!(program_counter_write_step.cycle_count(), control_transfer_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0024
    );
    assert_register_expectations(&machine, preserved_register_expectations);
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(target_step.instruction_address(), 0x0800_0020);
    assert_eq!(target_step.opcode_bits(), 0x0000_2606);
    assert_eq!(target_step.cycle_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(6).unwrap(), 6);
}

pub(super) fn assert_thumb_condition_failed_program_counter_load_fallthrough(
    mut machine: GbaMachine,
    opcode_bits: u32,
    instruction_cycle_count: u32,
    program_counter_load_opcode_bits: u32,
    control_transfer_cycle_count: u32,
    preserved_register_expectations: &[(usize, u32)],
    post_control_transfer_register_expectations: &[(usize, u32)],
) {
    let expected_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let instruction_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(instruction_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(instruction_step.instruction_address(), 0x0800_0000);
    assert_eq!(instruction_step.opcode_bits(), opcode_bits);
    assert_eq!(instruction_step.cycle_count(), instruction_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0006
    );
    assert_register_expectations(&machine, preserved_register_expectations);

    let program_counter_load_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(program_counter_load_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(program_counter_load_step.instruction_address(), 0x0800_0002);
    assert_eq!(program_counter_load_step.opcode_bits(), program_counter_load_opcode_bits);
    assert_eq!(program_counter_load_step.cycle_count(), control_transfer_cycle_count);
    assert_eq!(machine.arm7tdmi_register_file().program_status_register(), expected_program_status_register);
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        0x0800_0024
    );
    assert_register_expectations(&machine, post_control_transfer_register_expectations);
    assert_prefetch_state_cleared(&machine);

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(target_step.instruction_address(), 0x0800_0020);
    assert_eq!(target_step.opcode_bits(), 0x0000_2105);
    assert_eq!(target_step.cycle_count(), 2);
    assert_eq!(machine.arm7tdmi_register_file().read_register(1).unwrap(), 5);
}
