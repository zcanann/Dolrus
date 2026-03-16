use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

use super::super::GbaMachine;
use super::execution_test_support::{
    build_arm_game_pak_condition_failed_exception_prefetch_test_machine, build_arm_game_pak_exception_prefetch_test_machine,
    build_thumb_game_pak_exception_prefetch_test_machine, execute_instruction_cycle_counts,
};
use super::game_pak_prefetch_test_support::{RegisterExpectation, assert_register_expectation};

const ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS: u32 = 0x0000_0004;
const ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS: u32 = 0x0000_0008;

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_software_interrupt_exception_transfer_into_the_bios_vector() {
    assert_arm_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_exception_prefetch_test_machine(waitcnt, 0xEF12_3456, ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS, 0xE3A0_4004),
        0xEF12_3456,
        ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS,
        0xE3A0_4004,
        RegisterExpectation { register_index: 4, value: 4 },
        ArmPrivilegeMode::Supervisor,
    );
}

#[test]
fn arm_game_pak_prefetch_does_not_carry_across_undefined_instruction_exception_transfer_into_the_bios_vector() {
    assert_arm_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_exception_prefetch_test_machine(waitcnt, 0xEE12_3456, ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS, 0xE3A0_5005),
        0xEE12_3456,
        ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
        0xE3A0_5005,
        RegisterExpectation { register_index: 5, value: 5 },
        ArmPrivilegeMode::Undefined,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_software_interrupt_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_condition_failed_exception_prefetch_test_machine(waitcnt, 0x1F12_3456),
        0x1F12_3456,
    );
}

#[test]
fn arm_game_pak_prefetch_survives_a_condition_failed_undefined_instruction_and_accelerates_the_fallthrough_fetches() {
    assert_arm_condition_failed_exception_prefetch_behavior(
        |waitcnt| build_arm_game_pak_condition_failed_exception_prefetch_test_machine(waitcnt, 0x1E12_3456),
        0x1E12_3456,
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_software_interrupt_exception_transfer_into_the_bios_vector() {
    assert_thumb_exception_prefetch_behavior(
        |waitcnt| build_thumb_game_pak_exception_prefetch_test_machine(waitcnt, 0xDFAB, ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS, 0xE3A0_6006),
        0x0000_DFAB,
        ARM_SOFTWARE_INTERRUPT_VECTOR_ADDRESS,
        0xE3A0_6006,
        RegisterExpectation { register_index: 6, value: 6 },
        ArmPrivilegeMode::Supervisor,
    );
}

#[test]
fn thumb_game_pak_prefetch_does_not_carry_across_undefined_instruction_exception_transfer_into_the_bios_vector() {
    assert_thumb_exception_prefetch_behavior(
        |waitcnt| build_thumb_game_pak_exception_prefetch_test_machine(waitcnt, 0xDE34, ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS, 0xE3A0_7007),
        0x0000_DE34,
        ARM_UNDEFINED_INSTRUCTION_VECTOR_ADDRESS,
        0xE3A0_7007,
        RegisterExpectation { register_index: 7, value: 7 },
        ArmPrivilegeMode::Undefined,
    );
}

fn assert_arm_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    exception_opcode_bits: u32,
    vector_instruction_address: u32,
    vector_opcode_bits: u32,
    target_register_expectation: RegisterExpectation,
    expected_privilege_mode: ArmPrivilegeMode,
) {
    let mut baseline_machine = build_machine(0x0404);
    assert_arm_exception_machine_behavior(
        &mut baseline_machine,
        14,
        8,
        exception_opcode_bits,
        vector_instruction_address,
        vector_opcode_bits,
        target_register_expectation,
        expected_privilege_mode,
    );

    let mut prefetched_machine = build_machine(0x4404);
    assert_arm_exception_machine_behavior(
        &mut prefetched_machine,
        13,
        3,
        exception_opcode_bits,
        vector_instruction_address,
        vector_opcode_bits,
        target_register_expectation,
        expected_privilege_mode,
    );
}

fn assert_thumb_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    exception_opcode_bits: u32,
    vector_instruction_address: u32,
    vector_opcode_bits: u32,
    target_register_expectation: RegisterExpectation,
    expected_privilege_mode: ArmPrivilegeMode,
) {
    let mut baseline_machine = build_machine(0x0404);
    assert_thumb_exception_machine_behavior(
        &mut baseline_machine,
        11,
        5,
        exception_opcode_bits,
        vector_instruction_address,
        vector_opcode_bits,
        target_register_expectation,
        expected_privilege_mode,
    );

    let mut prefetched_machine = build_machine(0x4404);
    assert_thumb_exception_machine_behavior(
        &mut prefetched_machine,
        10,
        3,
        exception_opcode_bits,
        vector_instruction_address,
        vector_opcode_bits,
        target_register_expectation,
        expected_privilege_mode,
    );
}

fn assert_arm_condition_failed_exception_prefetch_behavior(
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

fn assert_arm_exception_machine_behavior(
    machine: &mut GbaMachine,
    expected_source_cycle_count: u32,
    expected_exception_cycle_count: u32,
    exception_opcode_bits: u32,
    vector_instruction_address: u32,
    vector_opcode_bits: u32,
    target_register_expectation: RegisterExpectation,
    expected_privilege_mode: ArmPrivilegeMode,
) {
    let expected_saved_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_post_exception_program_counter = vector_instruction_address.wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes().wrapping_mul(2));
    let source_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let exception_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(source_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(source_step.instruction_address(), 0x0800_0000);
    assert_eq!(source_step.opcode_bits(), 0xE590_1000);
    assert_eq!(source_step.cycle_count(), expected_source_cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    assert_eq!(exception_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(exception_step.instruction_address(), 0x0800_0004);
    assert_eq!(exception_step.opcode_bits(), exception_opcode_bits);
    assert_eq!(exception_step.cycle_count(), expected_exception_cycle_count);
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
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        expected_privilege_mode
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .irq_disabled()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .negative()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .carry()
    );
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
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0008
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_exception_program_counter
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), vector_instruction_address);
    assert_eq!(target_step.opcode_bits(), vector_opcode_bits);
    assert_eq!(target_step.cycle_count(), 1);
    assert_register_expectation(machine, target_register_expectation);
}

fn assert_thumb_exception_machine_behavior(
    machine: &mut GbaMachine,
    expected_source_cycle_count: u32,
    expected_exception_cycle_count: u32,
    exception_opcode_bits: u32,
    vector_instruction_address: u32,
    vector_opcode_bits: u32,
    target_register_expectation: RegisterExpectation,
    expected_privilege_mode: ArmPrivilegeMode,
) {
    let expected_saved_program_status_register = machine.arm7tdmi_register_file().program_status_register();
    let expected_post_exception_program_counter = vector_instruction_address.wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes().wrapping_mul(2));
    let source_step = machine.execute_next_arm7tdmi_instruction().unwrap();
    let exception_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(expected_saved_program_status_register.execution_mode(), ArmExecutionMode::Thumb);

    assert_eq!(source_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(source_step.instruction_address(), 0x0800_0000);
    assert_eq!(source_step.opcode_bits(), 0x0000_6801);
    assert_eq!(source_step.cycle_count(), expected_source_cycle_count);
    assert_register_expectation(
        machine,
        RegisterExpectation {
            register_index: 1,
            value: 0xCAFE_BABE,
        },
    );

    assert_eq!(exception_step.execution_mode(), ArmExecutionMode::Thumb);
    assert_eq!(exception_step.instruction_address(), 0x0800_0002);
    assert_eq!(exception_step.opcode_bits(), exception_opcode_bits);
    assert_eq!(exception_step.cycle_count(), expected_exception_cycle_count);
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
            .program_status_register()
            .try_privilege_mode()
            .unwrap(),
        expected_privilege_mode
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .irq_disabled()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .negative()
    );
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .carry()
    );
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
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0x0800_0004
    );
    assert_eq!(
        machine
            .arm7tdmi_register_file()
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap(),
        expected_post_exception_program_counter
    );

    let target_step = machine.execute_next_arm7tdmi_instruction().unwrap();

    assert_eq!(target_step.execution_mode(), ArmExecutionMode::Arm);
    assert_eq!(target_step.instruction_address(), vector_instruction_address);
    assert_eq!(target_step.opcode_bits(), vector_opcode_bits);
    assert_eq!(target_step.cycle_count(), 1);
    assert_register_expectation(machine, target_register_expectation);
}
