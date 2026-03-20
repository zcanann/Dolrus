use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::super::GbaMachine;
use super::super::prefetch_assertion_support::assert_prefetch_cycle_counts;
use super::super::prefetch_scenarios::RegisterExpectation;
use super::shared_rom_boundary_fallthrough_assertion_support::*;
use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;

const ARM_ROM1_TO_ROM2_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 5] = [17, 10, 4, 4, 4];
const ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [19, 1, 4, 4, 4];
const ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS: [u32; 5] = [17, 10, 4, 4, 4];
const ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [8, 1, 1, 1, 1];
const THUMB_ROM1_TO_ROM2_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 5] = [12, 5, 2, 2, 2];
const THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [12, 1, 1, 1, 2];
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS: [u32; 6] = [12, 5, 2, 2, 2, 2];
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [8, 1, 1, 1, 1, 1];

const ARM_ROM1_TO_ROM2_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2));
const ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 8));
const ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 6));
const ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 4));
const ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0008, 2));
const THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 3));
const THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 2));
const THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0002, 1));
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 8));
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 7));
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0002, 6));
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 5));
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0006, 4));
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0008, 3));

const ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF8;
const ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const ARM_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;
const ARM_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0008;
const THUMB_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const THUMB_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFE;
const THUMB_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const THUMB_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0002;
const THUMB_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;
const THUMB_ROM1_TO_ROM2_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0006;

const ARM_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_0014,
};
const THUMB_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000A,
};
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000C,
};
const ARM_ROM1_TO_ROM2_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [ARM_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION];
const THUMB_ROM1_TO_ROM2_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [THUMB_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION];
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION];

pub(in super::super::super) fn assert_arm_rom1_to_rom2_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_FALLTHROUGH_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);
    assert_rom_boundary_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            RomBoundaryFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_SOURCE_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[0],
                register_expectation: SOURCE_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: ARM_ROM1_TO_ROM2_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_FIRST_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_SECOND_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_THIRD_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_FOURTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_ROM1_TO_ROM2_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_seeded_prefetch_queue_extension_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);
    assert_rom_boundary_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            RomBoundaryFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_SOURCE_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[0],
                register_expectation: SOURCE_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_FIRST_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_SECOND_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SECOND_FALLTHROUGH_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_THIRD_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_FOURTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_ROM1_TO_ROM2_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM1_TO_ROM2_FALLTHROUGH_BASELINE_CYCLE_COUNTS,
        THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);
    assert_rom_boundary_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            RomBoundaryFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_SOURCE_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[0],
                register_expectation: SOURCE_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_SECOND_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_SECOND_FALLTHROUGH_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FOURTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_ROM1_TO_ROM2_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_seeded_prefetch_queue_extension_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);
    assert_rom_boundary_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            RomBoundaryFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_SOURCE_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[0],
                register_expectation: SOURCE_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_SECOND_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SECOND_FALLTHROUGH_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FOURTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE,
            },
            RomBoundaryFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FIFTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE,
            },
        ],
    );
}
