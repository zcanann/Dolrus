use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

use super::super::super::GbaMachine;
use super::super::execution_test_support::execute_instruction_cycle_counts;
use super::prefetch_assertion_support::{assert_register_expectation, assert_register_expectations};
use super::prefetch_scenarios::RegisterExpectation;

pub(in super::super) fn assert_arm_condition_failed_program_counter_write_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    preserved_register_expectations: &[RegisterExpectation],
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [14, 6, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [13, 1, 3, 6]);

    let mut prefetched_machine = build_machine(0x4404);
    let expected_program_status_register = prefetched_machine
        .arm7tdmi_register_file()
        .program_status_register();
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_condition_failed_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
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
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );

    assert_eq!(prefetched_condition_failed_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_condition_failed_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_condition_failed_step.opcode_bits(), condition_failed_opcode_bits);
    assert_eq!(prefetched_condition_failed_step.cycle_count(), 1);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

    assert_eq!(prefetched_first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_first_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(prefetched_first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(prefetched_first_fallthrough_step.cycle_count(), 3);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 4, value: 4 });
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

    assert_eq!(prefetched_second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_second_fallthrough_step.instruction_address(), 0x0800_000C);
    assert_eq!(prefetched_second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(prefetched_second_fallthrough_step.cycle_count(), 6);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 5, value: 5 });
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);
}

pub(in super::super) fn assert_arm_condition_failed_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [14, 6, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [13, 1, 3, 6]);

    let mut prefetched_machine = build_machine(0x4404);
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_condition_failed_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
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

    assert_eq!(prefetched_condition_failed_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_condition_failed_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_condition_failed_step.opcode_bits(), condition_failed_opcode_bits);
    assert_eq!(prefetched_condition_failed_step.cycle_count(), 1);
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }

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
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }
}

pub(in super::super) fn assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [14, 6, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [13, 1, 3, 6]);

    let mut prefetched_machine = build_machine(0x4404);
    let expected_program_status_register = prefetched_machine
        .arm7tdmi_register_file()
        .program_status_register();
    let expected_saved_program_status_register = prefetched_machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_condition_failed_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_first_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_second_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(expected_program_status_register.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(expected_saved_program_status_register.execution_mode(), ArmExecutionMode::Thumb);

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
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );

    assert_eq!(prefetched_condition_failed_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_condition_failed_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_condition_failed_step.opcode_bits(), condition_failed_opcode_bits);
    assert_eq!(prefetched_condition_failed_step.cycle_count(), 1);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );

    assert_eq!(prefetched_first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_first_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(prefetched_first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(prefetched_first_fallthrough_step.cycle_count(), 3);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 4, value: 4 });
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );

    assert_eq!(prefetched_second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_second_fallthrough_step.instruction_address(), 0x0800_000C);
    assert_eq!(prefetched_second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(prefetched_second_fallthrough_step.cycle_count(), 6);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 5, value: 5 });
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
}

pub(in super::super) fn assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [14, 6, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [13, 1, 3, 6]);

    let mut prefetched_machine = build_machine(0x4404);
    let expected_program_status_register = prefetched_machine
        .arm7tdmi_register_file()
        .program_status_register();
    let expected_saved_program_status_register = prefetched_machine
        .arm7tdmi_register_file()
        .saved_program_status_register()
        .unwrap();
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_condition_failed_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_first_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_second_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(expected_program_status_register.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(expected_saved_program_status_register.execution_mode(), ArmExecutionMode::Thumb);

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
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );

    assert_eq!(prefetched_condition_failed_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_condition_failed_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_condition_failed_step.opcode_bits(), condition_failed_opcode_bits);
    assert_eq!(prefetched_condition_failed_step.cycle_count(), 1);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }

    assert_eq!(prefetched_first_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_first_fallthrough_step.instruction_address(), 0x0800_0008);
    assert_eq!(prefetched_first_fallthrough_step.opcode_bits(), 0xE3A0_4004);
    assert_eq!(prefetched_first_fallthrough_step.cycle_count(), 3);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 4, value: 4 });
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );

    assert_eq!(prefetched_second_fallthrough_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_second_fallthrough_step.instruction_address(), 0x0800_000C);
    assert_eq!(prefetched_second_fallthrough_step.opcode_bits(), 0xE3A0_5005);
    assert_eq!(prefetched_second_fallthrough_step.cycle_count(), 6);
    assert_register_expectation(&prefetched_machine, RegisterExpectation { register_index: 5, value: 5 });
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .unwrap(),
        expected_saved_program_status_register
    );
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }
}

pub(in super::super) fn assert_thumb_condition_failed_branch_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [11, 3, 3, 3]);
    assert_eq!(prefetched_cycle_counts, [10, 1, 1, 1]);

    let mut prefetched_machine = build_machine(0x4404);
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_condition_failed_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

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

    assert_eq!(prefetched_condition_failed_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(prefetched_condition_failed_step.instruction_address(), 0x0800_0002);
    assert_eq!(prefetched_condition_failed_step.opcode_bits(), condition_failed_opcode_bits);
    assert_eq!(prefetched_condition_failed_step.cycle_count(), 1);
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

pub(in super::super) fn assert_arm_condition_failed_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x0404));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(0x4404));

    assert_eq!(baseline_cycle_counts, [14, 6, 6, 6]);
    assert_eq!(prefetched_cycle_counts, [13, 1, 3, 6]);

    let mut prefetched_machine = build_machine(0x4404);
    let expected_program_status_register = prefetched_machine
        .arm7tdmi_register_file()
        .program_status_register();
    let prefetched_source_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_condition_failed_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_first_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();
    let prefetched_second_fallthrough_step = prefetched_machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(expected_program_status_register.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(expected_program_status_register.try_privilege_mode().unwrap(), ArmPrivilegeMode::System);
    assert!(expected_program_status_register.zero());
    assert!(expected_program_status_register.carry());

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

    assert_eq!(prefetched_condition_failed_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(prefetched_condition_failed_step.instruction_address(), 0x0800_0004);
    assert_eq!(prefetched_condition_failed_step.opcode_bits(), condition_failed_opcode_bits);
    assert_eq!(prefetched_condition_failed_step.cycle_count(), 1);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .is_err()
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0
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
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register(),
        expected_program_status_register
    );
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .saved_program_status_register()
            .is_err()
    );
}
