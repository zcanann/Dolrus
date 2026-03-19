use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

use super::super::super::GbaMachine;
use super::prefetch_assertion_support::{
    assert_missing_saved_program_status_register, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_program_status_register,
    assert_program_status_register_execution_mode, assert_program_status_register_privilege_mode, assert_register_expectation, assert_register_expectations,
    assert_saved_program_status_register, read_program_status_register, read_saved_program_status_register,
};
use super::prefetch_scenarios::RegisterExpectation;

const CONDITION_FAILED_BASELINE_WAITCNT: u16 = 0x0404;
const CONDITION_FAILED_PREFETCHED_WAITCNT: u16 = 0x4404;

const ARM_CONDITION_FAILED_BASELINE_CYCLE_COUNTS: [u32; 4] = [14, 6, 6, 6];
const ARM_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS: [u32; 4] = [13, 1, 3, 6];
const ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_BASELINE_CYCLE_COUNTS: [u32; 4] = [14, 6, 6, 10];
const ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS: [u32; 4] = [13, 1, 3, 10];
const ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_BASELINE_CYCLE_COUNTS: [u32; 4] = [17, 10, 10, 4];
const ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS: [u32; 4] = [19, 1, 10, 4];
const THUMB_CONDITION_FAILED_BASELINE_CYCLE_COUNTS: [u32; 4] = [11, 3, 3, 3];
const THUMB_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS: [u32; 4] = [10, 1, 1, 1];
const THUMB_ROM0_TO_ROM1_CONDITION_FAILED_BASELINE_CYCLE_COUNTS: [u32; 4] = [11, 3, 3, 5];
const THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS: [u32; 4] = [12, 1, 1, 1];

const ARM_CONDITION_FAILED_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
const ARM_CONDITION_FAILED_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_4004;
const ARM_CONDITION_FAILED_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_5005;
const ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF4;
const ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
const ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF4;
const ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF8;
const ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const THUMB_CONDITION_FAILED_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
const THUMB_CONDITION_FAILED_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2505;
const THUMB_CONDITION_FAILED_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2606;
const THUMB_ROM0_TO_ROM1_CONDITION_FAILED_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFA;
const THUMB_ROM0_TO_ROM1_CONDITION_FAILED_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const THUMB_ROM0_TO_ROM1_CONDITION_FAILED_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFE;
const THUMB_ROM0_TO_ROM1_CONDITION_FAILED_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;

const SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
const ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
const THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
const THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };

pub(in super::super) fn assert_arm_condition_failed_program_counter_write_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    preserved_register_expectations: &[RegisterExpectation],
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);

    assert_prefetched_arm_condition_failed_source_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

    assert_prefetched_arm_condition_failed_first_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

    assert_prefetched_arm_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);
}

pub(in super::super) fn assert_arm_condition_failed_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);

    assert_prefetched_arm_condition_failed_source_step(&mut prefetched_machine);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }

    assert_prefetched_arm_condition_failed_first_fallthrough_step(&mut prefetched_machine);

    assert_prefetched_arm_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }
}

pub(in super::super) fn assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    preserved_register_expectations: &[RegisterExpectation],
) {
    assert_arm_rom0_to_rom1_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_source_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_first_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);
}

pub(in super::super) fn assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_rom0_to_rom1_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_source_step(&mut prefetched_machine);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }

    assert_prefetched_arm_rom0_to_rom1_condition_failed_first_fallthrough_step(&mut prefetched_machine);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }
}

pub(in super::super) fn assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_rom1_to_rom2_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_source_step(&mut prefetched_machine);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }

    assert_prefetched_arm_rom1_to_rom2_condition_failed_first_fallthrough_step(&mut prefetched_machine);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }
}

pub(in super::super) fn assert_arm_rom1_to_rom2_condition_failed_program_counter_write_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    preserved_register_expectations: &[RegisterExpectation],
) {
    assert_arm_rom1_to_rom2_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_source_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_first_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);
}

pub(in super::super) fn assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let expected_saved_program_status_register = read_saved_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_execution_mode(expected_saved_program_status_register, ArmExecutionMode::Thumb);

    assert_prefetched_arm_condition_failed_source_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);

    assert_prefetched_arm_condition_failed_first_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);
}

pub(in super::super) fn assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_rom0_to_rom1_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let expected_saved_program_status_register = read_saved_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_execution_mode(expected_saved_program_status_register, ArmExecutionMode::Thumb);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_source_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_first_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);
}

pub(in super::super) fn assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_rom1_to_rom2_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let expected_saved_program_status_register = read_saved_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_execution_mode(expected_saved_program_status_register, ArmExecutionMode::Thumb);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_source_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_first_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);
}

pub(in super::super) fn assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let expected_saved_program_status_register = read_saved_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_execution_mode(expected_saved_program_status_register, ArmExecutionMode::Thumb);

    assert_prefetched_arm_condition_failed_source_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }

    assert_prefetched_arm_condition_failed_first_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }
}

pub(in super::super) fn assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_rom0_to_rom1_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let expected_saved_program_status_register = read_saved_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_execution_mode(expected_saved_program_status_register, ArmExecutionMode::Thumb);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_source_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }

    assert_prefetched_arm_rom0_to_rom1_condition_failed_first_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }
}

pub(in super::super) fn assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_rom1_to_rom2_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let expected_saved_program_status_register = read_saved_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_execution_mode(expected_saved_program_status_register, ArmExecutionMode::Thumb);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_source_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }

    assert_prefetched_arm_rom1_to_rom2_condition_failed_first_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_rom1_to_rom2_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);
    if let Some(register_expectation) = post_condition_failed_register_expectation {
        assert_register_expectation(&prefetched_machine, register_expectation);
    }
}

pub(in super::super) fn assert_thumb_condition_failed_branch_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_thumb_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);

    assert_prefetched_thumb_condition_failed_source_step(&mut prefetched_machine);

    assert_prefetched_thumb_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );

    assert_prefetched_thumb_condition_failed_first_fallthrough_step(&mut prefetched_machine);

    assert_prefetched_thumb_condition_failed_second_fallthrough_step(&mut prefetched_machine);
}

pub(in super::super) fn assert_thumb_rom0_to_rom1_condition_failed_branch_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_thumb_rom0_to_rom1_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);

    assert_prefetched_thumb_rom0_to_rom1_condition_failed_source_step(&mut prefetched_machine);

    assert_prefetched_thumb_rom0_to_rom1_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );

    assert_prefetched_thumb_rom0_to_rom1_condition_failed_first_fallthrough_step(&mut prefetched_machine);

    assert_prefetched_thumb_rom0_to_rom1_condition_failed_second_fallthrough_step(&mut prefetched_machine);
}

pub(in super::super) fn assert_arm_condition_failed_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_privilege_mode(expected_program_status_register, ArmPrivilegeMode::System);
    assert!(expected_program_status_register.zero());
    assert!(expected_program_status_register.carry());

    assert_prefetched_arm_condition_failed_source_step(&mut prefetched_machine);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_missing_saved_program_status_register(&prefetched_machine);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0
    );

    assert_prefetched_arm_condition_failed_first_fallthrough_step(&mut prefetched_machine);

    assert_prefetched_arm_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_missing_saved_program_status_register(&prefetched_machine);
}

pub(in super::super) fn assert_arm_rom0_to_rom1_condition_failed_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_rom0_to_rom1_condition_failed_prefetch_cycle_counts(build_machine);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_privilege_mode(expected_program_status_register, ArmPrivilegeMode::System);
    assert!(expected_program_status_register.zero());
    assert!(expected_program_status_register.carry());

    assert_prefetched_arm_rom0_to_rom1_condition_failed_source_step(&mut prefetched_machine);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_missing_saved_program_status_register(&prefetched_machine);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0
    );

    assert_prefetched_arm_rom0_to_rom1_condition_failed_first_fallthrough_step(&mut prefetched_machine);

    assert_prefetched_arm_rom0_to_rom1_condition_failed_second_fallthrough_step(&mut prefetched_machine);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_missing_saved_program_status_register(&prefetched_machine);
}

fn assert_arm_condition_failed_prefetch_cycle_counts(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        CONDITION_FAILED_BASELINE_WAITCNT,
        CONDITION_FAILED_PREFETCHED_WAITCNT,
        ARM_CONDITION_FAILED_BASELINE_CYCLE_COUNTS,
        ARM_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS,
    );
}

fn assert_thumb_condition_failed_prefetch_cycle_counts(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        CONDITION_FAILED_BASELINE_WAITCNT,
        CONDITION_FAILED_PREFETCHED_WAITCNT,
        THUMB_CONDITION_FAILED_BASELINE_CYCLE_COUNTS,
        THUMB_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS,
    );
}

fn assert_arm_rom0_to_rom1_condition_failed_prefetch_cycle_counts(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        CONDITION_FAILED_BASELINE_WAITCNT,
        CONDITION_FAILED_PREFETCHED_WAITCNT,
        ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_BASELINE_CYCLE_COUNTS,
        ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS,
    );
}

fn assert_arm_rom1_to_rom2_condition_failed_prefetch_cycle_counts(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        CONDITION_FAILED_BASELINE_WAITCNT,
        CONDITION_FAILED_PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS,
    );
}

fn assert_thumb_rom0_to_rom1_condition_failed_prefetch_cycle_counts(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        CONDITION_FAILED_BASELINE_WAITCNT,
        CONDITION_FAILED_PREFETCHED_WAITCNT,
        THUMB_ROM0_TO_ROM1_CONDITION_FAILED_BASELINE_CYCLE_COUNTS,
        THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS,
    );
}

fn assert_prefetched_arm_condition_failed_source_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        0x0800_0000,
        ARM_CONDITION_FAILED_SOURCE_OPCODE_BITS,
        ARM_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(machine, SOURCE_REGISTER_EXPECTATION);
}

fn assert_prefetched_arm_condition_failed_step(
    machine: &mut GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        0x0800_0004,
        condition_failed_opcode_bits,
        ARM_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[1],
    );
}

fn assert_prefetched_arm_condition_failed_first_fallthrough_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        0x0800_0008,
        ARM_CONDITION_FAILED_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(machine, ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
}

fn assert_prefetched_arm_condition_failed_second_fallthrough_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        0x0800_000C,
        ARM_CONDITION_FAILED_SECOND_FALLTHROUGH_OPCODE_BITS,
        ARM_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(machine, ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
}

fn assert_prefetched_arm_rom0_to_rom1_condition_failed_source_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_SOURCE_INSTRUCTION_ADDRESS,
        ARM_CONDITION_FAILED_SOURCE_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(machine, SOURCE_REGISTER_EXPECTATION);
}

fn assert_prefetched_arm_rom0_to_rom1_condition_failed_step(
    machine: &mut GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_INSTRUCTION_ADDRESS,
        condition_failed_opcode_bits,
        ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[1],
    );
}

fn assert_prefetched_arm_rom0_to_rom1_condition_failed_first_fallthrough_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_CONDITION_FAILED_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(machine, ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
}

fn assert_prefetched_arm_rom0_to_rom1_condition_failed_second_fallthrough_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_CONDITION_FAILED_SECOND_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(machine, ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
}

fn assert_prefetched_arm_rom1_to_rom2_condition_failed_source_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_SOURCE_INSTRUCTION_ADDRESS,
        ARM_CONDITION_FAILED_SOURCE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(machine, SOURCE_REGISTER_EXPECTATION);
}

fn assert_prefetched_arm_rom1_to_rom2_condition_failed_step(
    machine: &mut GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_INSTRUCTION_ADDRESS,
        condition_failed_opcode_bits,
        ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[1],
    );
}

fn assert_prefetched_arm_rom1_to_rom2_condition_failed_first_fallthrough_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_CONDITION_FAILED_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(machine, ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
}

fn assert_prefetched_arm_rom1_to_rom2_condition_failed_second_fallthrough_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_CONDITION_FAILED_SECOND_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_NON_BRANCH_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(machine, ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
}

fn assert_prefetched_thumb_condition_failed_source_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        0x0800_0000,
        THUMB_CONDITION_FAILED_SOURCE_OPCODE_BITS,
        THUMB_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(machine, SOURCE_REGISTER_EXPECTATION);
}

fn assert_prefetched_thumb_condition_failed_step(
    machine: &mut GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        0x0800_0002,
        condition_failed_opcode_bits,
        THUMB_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[1],
    );
}

fn assert_prefetched_thumb_condition_failed_first_fallthrough_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        0x0800_0004,
        THUMB_CONDITION_FAILED_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(machine, THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
}

fn assert_prefetched_thumb_condition_failed_second_fallthrough_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        0x0800_0006,
        THUMB_CONDITION_FAILED_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(machine, THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
}

fn assert_prefetched_thumb_rom0_to_rom1_condition_failed_source_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_CONDITION_FAILED_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_CONDITION_FAILED_SOURCE_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(machine, SOURCE_REGISTER_EXPECTATION);
}

fn assert_prefetched_thumb_rom0_to_rom1_condition_failed_step(
    machine: &mut GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_CONDITION_FAILED_INSTRUCTION_ADDRESS,
        condition_failed_opcode_bits,
        THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[1],
    );
}

fn assert_prefetched_thumb_rom0_to_rom1_condition_failed_first_fallthrough_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_CONDITION_FAILED_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_CONDITION_FAILED_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(machine, THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
}

fn assert_prefetched_thumb_rom0_to_rom1_condition_failed_second_fallthrough_step(machine: &mut GbaMachine) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_CONDITION_FAILED_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_CONDITION_FAILED_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(machine, THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
}
