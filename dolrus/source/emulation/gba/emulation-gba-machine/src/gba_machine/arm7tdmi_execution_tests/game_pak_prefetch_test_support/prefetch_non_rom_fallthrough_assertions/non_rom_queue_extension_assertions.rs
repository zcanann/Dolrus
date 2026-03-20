use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation,
};
use super::shared_non_rom_fallthrough_assertion_support::{
    ARM_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS, ARM_FIFTH_FALLTHROUGH_OPCODE_BITS, ARM_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION,
    ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS, ARM_FIRST_FALLTHROUGH_OPCODE_BITS, ARM_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
    ARM_FOURTH_FALLTHROUGH_OPCODE_BITS, ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION, ARM_QUEUE_EXTENSION_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
    ARM_QUEUE_EXTENSION_LOAD_OPCODE_BITS, ARM_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS, ARM_SECOND_LOAD_REGISTER_EXPECTATION, ARM_SOURCE_INSTRUCTION_ADDRESS,
    ARM_SOURCE_OPCODE_BITS, ARM_SOURCE_REGISTER_EXPECTATION, ARM_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS, ARM_THIRD_FALLTHROUGH_OPCODE_BITS,
    ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION, BASELINE_WAITCNT, FIRST_FALLTHROUGH_REGISTER_EXPECTATION, NO_ADDITIONAL_REGISTER_EXPECTATIONS,
    NonRomFallthroughStepExpectation, PREFETCHED_WAITCNT, THUMB_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS, THUMB_FIFTH_FALLTHROUGH_OPCODE_BITS,
    THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION, THUMB_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS, THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
    THUMB_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS, THUMB_FOURTH_FALLTHROUGH_OPCODE_BITS, THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION,
    THUMB_QUEUE_EXTENSION_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS, THUMB_QUEUE_EXTENSION_LOAD_OPCODE_BITS, THUMB_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
    THUMB_SECOND_LOAD_REGISTER_EXPECTATION, THUMB_SEVENTH_FALLTHROUGH_INSTRUCTION_ADDRESS, THUMB_SEVENTH_FALLTHROUGH_OPCODE_BITS,
    THUMB_SEVENTH_FALLTHROUGH_REGISTER_EXPECTATION, THUMB_SIXTH_FALLTHROUGH_INSTRUCTION_ADDRESS, THUMB_SIXTH_FALLTHROUGH_OPCODE_BITS,
    THUMB_SIXTH_FALLTHROUGH_REGISTER_EXPECTATION, THUMB_SOURCE_INSTRUCTION_ADDRESS, THUMB_SOURCE_OPCODE_BITS, THUMB_SOURCE_REGISTER_EXPECTATION,
    THUMB_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS, THUMB_THIRD_FALLTHROUGH_OPCODE_BITS, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION,
    assert_non_rom_fallthrough_steps,
};

const ARM_NON_ROM_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS: [u32; 6] = [13, 4, 11, 4, 4, 4];
const ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [11, 1, 8, 1, 1, 1];
const THUMB_NON_ROM_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS: [u32; 8] = [11, 2, 9, 2, 2, 2, 2, 2];
const THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS: [u32; 8] = [9, 1, 8, 1, 1, 1, 1, 1];

const ARM_NON_ROM_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 6));
const ARM_NON_ROM_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 4));
const ARM_NON_ROM_QUEUE_EXTENSION_POST_SECOND_LOAD_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 8));
const ARM_NON_ROM_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0010, 6));
const ARM_NON_ROM_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0014, 4));
const ARM_NON_ROM_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0018, 2));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 6));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 5));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_SECOND_LOAD_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0006, 8));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 7));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000A, 6));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 5));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_SIXTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000E, 4));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_SEVENTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0010, 3));

pub(in super::super::super) fn assert_arm_non_rom_prefetch_queue_extension_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_NON_ROM_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS,
        ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_SOURCE_INSTRUCTION_ADDRESS,
        ARM_SOURCE_OPCODE_BITS,
        ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_NON_ROM_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE);
    assert_non_rom_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            NonRomFallthroughStepExpectation {
                instruction_address: ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_FIRST_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: ARM_NON_ROM_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: ARM_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_QUEUE_EXTENSION_LOAD_OPCODE_BITS,
                cycle_count: ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_SECOND_LOAD_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: ARM_NON_ROM_QUEUE_EXTENSION_POST_SECOND_LOAD_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: ARM_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_THIRD_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: ARM_NON_ROM_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: ARM_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_FOURTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: ARM_NON_ROM_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: ARM_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_FIFTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: ARM_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_QUEUE_EXTENSION_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: ARM_NON_ROM_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE,
            },
        ],
    );
}

pub(in super::super::super) fn assert_thumb_non_rom_prefetch_queue_extension_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_NON_ROM_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS,
        THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_SOURCE_OPCODE_BITS,
        THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE);
    assert_non_rom_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_NON_ROM_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_QUEUE_EXTENSION_LOAD_OPCODE_BITS,
                cycle_count: THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_SECOND_LOAD_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_NON_ROM_QUEUE_EXTENSION_POST_SECOND_LOAD_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_NON_ROM_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FOURTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_NON_ROM_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FIFTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_NON_ROM_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_SIXTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_SIXTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[6],
                register_expectation: THUMB_SIXTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_NON_ROM_QUEUE_EXTENSION_POST_SIXTH_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_SEVENTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_SEVENTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[7],
                register_expectation: THUMB_SEVENTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_QUEUE_EXTENSION_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_NON_ROM_QUEUE_EXTENSION_POST_SEVENTH_FALLTHROUGH_PREFETCH_STATE,
            },
        ],
    );
}
