use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::super::GbaMachine;
use super::shared_internal_wait_assertion_support::{
    ThreeStepInternalWaitPrefetchProfile, TwoStepInternalWaitPrefetchProfile, assert_three_step_internal_wait_prefetch_behavior,
    assert_two_step_internal_wait_prefetch_behavior,
};
use crate::gba_machine::arm7tdmi_execution_tests::game_pak_prefetch_test_support::prefetch_scenarios::RegisterExpectation;
use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;

const ARM_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;
const ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;
const THUMB_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFE;
const THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0002;
const THUMB_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFE;
const THUMB_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const THUMB_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0002;

const ARM_REGISTER_SHIFT_OPCODE_BITS: u32 = 0xE1A0_1210;
const ARM_MULTIPLY_OPCODE_BITS: u32 = 0xE001_0392;
const ARM_MOVE_R3_OPCODE_BITS: u32 = 0xE3A0_3003;
const ARM_MOVE_R4_OPCODE_BITS: u32 = 0xE3A0_4004;
const ARM_MOVE_R5_OPCODE_BITS: u32 = 0xE3A0_5005;
const THUMB_REGISTER_SHIFT_OPCODE_BITS: u32 = 0x0000_4091;
const THUMB_MULTIPLY_OPCODE_BITS: u32 = 0x0000_4351;
const THUMB_MOVE_R3_OPCODE_BITS: u32 = 0x0000_2303;
const THUMB_MOVE_R4_OPCODE_BITS: u32 = 0x0000_2404;
const THUMB_MOVE_R5_OPCODE_BITS: u32 = 0x0000_2505;

const ARM_REGISTER_SHIFT_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 6 };
const ARM_MULTIPLY_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0x2468_ACF0,
};
const ARM_ROM0_TO_ROM1_REGISTER_SHIFT_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const ARM_ROM0_TO_ROM1_MULTIPLY_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const ARM_ROM0_TO_ROM1_MULTIPLY_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
const THUMB_REGISTER_SHIFT_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 6 };
const THUMB_MULTIPLY_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0x2468_ACF0,
};
const THUMB_ROM0_TO_ROM1_REGISTER_SHIFT_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const THUMB_ROM0_TO_ROM1_MULTIPLY_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const THUMB_ROM0_TO_ROM1_MULTIPLY_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };

const ARM_ROM0_TO_ROM1_REGISTER_SHIFT_PREFETCH_PROFILE: TwoStepInternalWaitPrefetchProfile = TwoStepInternalWaitPrefetchProfile {
    instruction_execution_mode: ArmExecutionMode::Arm,
    source_instruction_address: ARM_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS,
    first_fallthrough_instruction_address: ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
    source_opcode_bits: ARM_REGISTER_SHIFT_OPCODE_BITS,
    first_fallthrough_opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
    baseline_cycle_counts: [7, 10],
    prefetched_cycle_counts: [9, 5],
    source_register_expectation: ARM_REGISTER_SHIFT_SOURCE_REGISTER_EXPECTATION,
    first_fallthrough_register_expectation: ARM_ROM0_TO_ROM1_REGISTER_SHIFT_FALLTHROUGH_REGISTER_EXPECTATION,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 1)),
    post_first_fallthrough_prefetch_state: None,
    final_program_counter_expectation: RegisterExpectation {
        register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        value: 0x0A00_000C,
    },
};

const ARM_ROM0_TO_ROM1_MULTIPLY_PREFETCH_PROFILE: ThreeStepInternalWaitPrefetchProfile = ThreeStepInternalWaitPrefetchProfile {
    instruction_execution_mode: ArmExecutionMode::Arm,
    source_instruction_address: ARM_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS,
    first_fallthrough_instruction_address: ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
    second_fallthrough_instruction_address: ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
    source_opcode_bits: ARM_MULTIPLY_OPCODE_BITS,
    first_fallthrough_opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
    second_fallthrough_opcode_bits: ARM_MOVE_R5_OPCODE_BITS,
    baseline_cycle_counts: [10, 10, 10],
    prefetched_cycle_counts: [9, 5, 10],
    source_register_expectation: ARM_MULTIPLY_SOURCE_REGISTER_EXPECTATION,
    first_fallthrough_register_expectation: ARM_ROM0_TO_ROM1_MULTIPLY_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
    second_fallthrough_register_expectation: ARM_ROM0_TO_ROM1_MULTIPLY_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 1)),
    post_first_fallthrough_prefetch_state: None,
    post_second_fallthrough_prefetch_state: None,
    final_program_counter_expectation: RegisterExpectation {
        register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        value: 0x0A00_0010,
    },
};

const THUMB_ROM0_TO_ROM1_REGISTER_SHIFT_PREFETCH_PROFILE: TwoStepInternalWaitPrefetchProfile = TwoStepInternalWaitPrefetchProfile {
    instruction_execution_mode: ArmExecutionMode::Thumb,
    source_instruction_address: THUMB_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS,
    first_fallthrough_instruction_address: THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
    source_opcode_bits: THUMB_REGISTER_SHIFT_OPCODE_BITS,
    first_fallthrough_opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
    baseline_cycle_counts: [5, 5],
    prefetched_cycle_counts: [7, 1],
    source_register_expectation: THUMB_REGISTER_SHIFT_SOURCE_REGISTER_EXPECTATION,
    first_fallthrough_register_expectation: THUMB_ROM0_TO_ROM1_REGISTER_SHIFT_FALLTHROUGH_REGISTER_EXPECTATION,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 1)),
    post_first_fallthrough_prefetch_state: None,
    final_program_counter_expectation: RegisterExpectation {
        register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        value: 0x0A00_0006,
    },
};

const THUMB_ROM0_TO_ROM1_MULTIPLY_PREFETCH_PROFILE: ThreeStepInternalWaitPrefetchProfile = ThreeStepInternalWaitPrefetchProfile {
    instruction_execution_mode: ArmExecutionMode::Thumb,
    source_instruction_address: THUMB_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS,
    first_fallthrough_instruction_address: THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
    second_fallthrough_instruction_address: THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
    source_opcode_bits: THUMB_MULTIPLY_OPCODE_BITS,
    first_fallthrough_opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
    second_fallthrough_opcode_bits: THUMB_MOVE_R5_OPCODE_BITS,
    baseline_cycle_counts: [8, 5, 5],
    prefetched_cycle_counts: [7, 1, 5],
    source_register_expectation: THUMB_MULTIPLY_SOURCE_REGISTER_EXPECTATION,
    first_fallthrough_register_expectation: THUMB_ROM0_TO_ROM1_MULTIPLY_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
    second_fallthrough_register_expectation: THUMB_ROM0_TO_ROM1_MULTIPLY_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 1)),
    post_first_fallthrough_prefetch_state: None,
    post_second_fallthrough_prefetch_state: None,
    final_program_counter_expectation: RegisterExpectation {
        register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        value: 0x0A00_0008,
    },
};

const ARM_ROM1_TO_ROM2_REGISTER_SHIFT_PREFETCH_PROFILE: TwoStepInternalWaitPrefetchProfile = TwoStepInternalWaitPrefetchProfile {
    instruction_execution_mode: ArmExecutionMode::Arm,
    source_instruction_address: ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
    first_fallthrough_instruction_address: ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
    source_opcode_bits: ARM_REGISTER_SHIFT_OPCODE_BITS,
    first_fallthrough_opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
    baseline_cycle_counts: [11, 4],
    prefetched_cycle_counts: [12, 2],
    source_register_expectation: ARM_REGISTER_SHIFT_SOURCE_REGISTER_EXPECTATION,
    first_fallthrough_register_expectation: ARM_ROM0_TO_ROM1_REGISTER_SHIFT_FALLTHROUGH_REGISTER_EXPECTATION,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 1)),
    post_first_fallthrough_prefetch_state: None,
    final_program_counter_expectation: RegisterExpectation {
        register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        value: 0x0C00_000C,
    },
};

const ARM_ROM1_TO_ROM2_MULTIPLY_PREFETCH_PROFILE: ThreeStepInternalWaitPrefetchProfile = ThreeStepInternalWaitPrefetchProfile {
    instruction_execution_mode: ArmExecutionMode::Arm,
    source_instruction_address: ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
    first_fallthrough_instruction_address: ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
    second_fallthrough_instruction_address: ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
    source_opcode_bits: ARM_MULTIPLY_OPCODE_BITS,
    first_fallthrough_opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
    second_fallthrough_opcode_bits: ARM_MOVE_R5_OPCODE_BITS,
    baseline_cycle_counts: [14, 4, 4],
    prefetched_cycle_counts: [14, 1, 2],
    source_register_expectation: ARM_MULTIPLY_SOURCE_REGISTER_EXPECTATION,
    first_fallthrough_register_expectation: ARM_ROM0_TO_ROM1_MULTIPLY_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
    second_fallthrough_register_expectation: ARM_ROM0_TO_ROM1_MULTIPLY_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 3)),
    post_first_fallthrough_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 1)),
    post_second_fallthrough_prefetch_state: None,
    final_program_counter_expectation: RegisterExpectation {
        register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        value: 0x0C00_0010,
    },
};

const THUMB_ROM1_TO_ROM2_REGISTER_SHIFT_PREFETCH_PROFILE: TwoStepInternalWaitPrefetchProfile = TwoStepInternalWaitPrefetchProfile {
    instruction_execution_mode: ArmExecutionMode::Thumb,
    source_instruction_address: THUMB_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
    first_fallthrough_instruction_address: THUMB_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
    source_opcode_bits: THUMB_REGISTER_SHIFT_OPCODE_BITS,
    first_fallthrough_opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
    baseline_cycle_counts: [6, 2],
    prefetched_cycle_counts: [7, 1],
    source_register_expectation: THUMB_REGISTER_SHIFT_SOURCE_REGISTER_EXPECTATION,
    first_fallthrough_register_expectation: THUMB_ROM0_TO_ROM1_REGISTER_SHIFT_FALLTHROUGH_REGISTER_EXPECTATION,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 1)),
    post_first_fallthrough_prefetch_state: None,
    final_program_counter_expectation: RegisterExpectation {
        register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        value: 0x0C00_0006,
    },
};

const THUMB_ROM1_TO_ROM2_MULTIPLY_PREFETCH_PROFILE: ThreeStepInternalWaitPrefetchProfile = ThreeStepInternalWaitPrefetchProfile {
    instruction_execution_mode: ArmExecutionMode::Thumb,
    source_instruction_address: THUMB_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
    first_fallthrough_instruction_address: THUMB_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
    second_fallthrough_instruction_address: THUMB_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
    source_opcode_bits: THUMB_MULTIPLY_OPCODE_BITS,
    first_fallthrough_opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
    second_fallthrough_opcode_bits: THUMB_MOVE_R5_OPCODE_BITS,
    baseline_cycle_counts: [9, 2, 2],
    prefetched_cycle_counts: [9, 1, 1],
    source_register_expectation: THUMB_MULTIPLY_SOURCE_REGISTER_EXPECTATION,
    first_fallthrough_register_expectation: THUMB_ROM0_TO_ROM1_MULTIPLY_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
    second_fallthrough_register_expectation: THUMB_ROM0_TO_ROM1_MULTIPLY_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 3)),
    post_first_fallthrough_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0002, 2)),
    post_second_fallthrough_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 1)),
    final_program_counter_expectation: RegisterExpectation {
        register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        value: 0x0C00_0008,
    },
};

pub(in super::super::super) fn assert_arm_rom0_to_rom1_register_shift_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_two_step_internal_wait_prefetch_behavior(build_machine, ARM_ROM0_TO_ROM1_REGISTER_SHIFT_PREFETCH_PROFILE);
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_multiply_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_three_step_internal_wait_prefetch_behavior(build_machine, ARM_ROM0_TO_ROM1_MULTIPLY_PREFETCH_PROFILE);
}

pub(in super::super::super) fn assert_thumb_rom0_to_rom1_register_shift_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_two_step_internal_wait_prefetch_behavior(build_machine, THUMB_ROM0_TO_ROM1_REGISTER_SHIFT_PREFETCH_PROFILE);
}

pub(in super::super::super) fn assert_thumb_rom0_to_rom1_multiply_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_three_step_internal_wait_prefetch_behavior(build_machine, THUMB_ROM0_TO_ROM1_MULTIPLY_PREFETCH_PROFILE);
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_register_shift_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_two_step_internal_wait_prefetch_behavior(build_machine, ARM_ROM1_TO_ROM2_REGISTER_SHIFT_PREFETCH_PROFILE);
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_multiply_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_three_step_internal_wait_prefetch_behavior(build_machine, ARM_ROM1_TO_ROM2_MULTIPLY_PREFETCH_PROFILE);
}

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_register_shift_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_two_step_internal_wait_prefetch_behavior(build_machine, THUMB_ROM1_TO_ROM2_REGISTER_SHIFT_PREFETCH_PROFILE);
}

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_multiply_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_three_step_internal_wait_prefetch_behavior(build_machine, THUMB_ROM1_TO_ROM2_MULTIPLY_PREFETCH_PROFILE);
}
