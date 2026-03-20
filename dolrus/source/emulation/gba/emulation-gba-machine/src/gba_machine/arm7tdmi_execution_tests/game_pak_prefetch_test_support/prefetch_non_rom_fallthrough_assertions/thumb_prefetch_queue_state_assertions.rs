use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation,
};
use super::shared_non_rom_fallthrough_assertion_support::{
    BASELINE_WAITCNT, FIRST_FALLTHROUGH_REGISTER_EXPECTATION, NO_ADDITIONAL_REGISTER_EXPECTATIONS, NonRomFallthroughStepExpectation, PREFETCHED_WAITCNT,
    SECOND_FALLTHROUGH_REGISTER_EXPECTATION, THUMB_FIFTH_FALLTHROUGH_OPCODE_BITS, THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION,
    THUMB_FIRST_FALLTHROUGH_OPCODE_BITS, THUMB_FOURTH_FALLTHROUGH_OPCODE_BITS, THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION,
    THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_OPCODE_BITS, THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_REGISTER_EXPECTATION,
    THUMB_PREFETCH_CAPACITY_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS, THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_OPCODE_BITS,
    THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_REGISTER_EXPECTATION, THUMB_SECOND_FALLTHROUGH_OPCODE_BITS, THUMB_SEVENTH_FALLTHROUGH_OPCODE_BITS,
    THUMB_SEVENTH_FALLTHROUGH_REGISTER_EXPECTATION, THUMB_SIXTH_FALLTHROUGH_OPCODE_BITS, THUMB_SIXTH_FALLTHROUGH_REGISTER_EXPECTATION,
    THUMB_SOURCE_OPCODE_BITS, THUMB_SOURCE_REGISTER_EXPECTATION, THUMB_STALE_PREFETCH_STATE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
    THUMB_THIRD_FALLTHROUGH_OPCODE_BITS, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION, assert_non_rom_fallthrough_steps,
};

const THUMB_STALE_PREFETCH_STATE_BASELINE_CYCLE_COUNTS: [u32; 4] = [9, 2, 2, 2];
const THUMB_STALE_PREFETCH_STATE_PREFETCHED_CYCLE_COUNTS: [u32; 4] = [9, 1, 1, 1];
const THUMB_PREFETCH_CAPACITY_BASELINE_CYCLE_COUNTS: [u32; 10] = [9, 2, 2, 2, 2, 2, 2, 2, 2, 2];
const THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS: [u32; 10] = [8, 1, 1, 1, 1, 1, 1, 1, 1, 2];

const THUMB_STALE_STATE_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
const THUMB_STALE_STATE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const THUMB_STALE_STATE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0006;
const THUMB_STALE_STATE_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0008;

const THUMB_PREFETCH_CAPACITY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
const THUMB_PREFETCH_CAPACITY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const THUMB_PREFETCH_CAPACITY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0006;
const THUMB_PREFETCH_CAPACITY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0008;
const THUMB_PREFETCH_CAPACITY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_000A;
const THUMB_PREFETCH_CAPACITY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_000C;
const THUMB_PREFETCH_CAPACITY_SIXTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_000E;
const THUMB_PREFETCH_CAPACITY_SEVENTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0010;
const THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0012;
const THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0014;

const THUMB_STALE_PREFETCH_STATE_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0006, 5));
const THUMB_STALE_PREFETCH_STATE_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 4));
const THUMB_STALE_PREFETCH_STATE_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000A, 3));
const THUMB_PREFETCH_CAPACITY_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0006, 7));
const THUMB_PREFETCH_CAPACITY_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 6));
const THUMB_PREFETCH_CAPACITY_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000A, 5));
const THUMB_PREFETCH_CAPACITY_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 4));
const THUMB_PREFETCH_CAPACITY_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000E, 3));
const THUMB_PREFETCH_CAPACITY_POST_SIXTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0010, 2));
const THUMB_PREFETCH_CAPACITY_POST_SEVENTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0012, 1));

pub(in super::super::super) fn assert_thumb_stale_prefetch_state_replacement_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_STALE_PREFETCH_STATE_BASELINE_CYCLE_COUNTS,
        THUMB_STALE_PREFETCH_STATE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_STALE_STATE_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_SOURCE_OPCODE_BITS,
        THUMB_STALE_PREFETCH_STATE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 6)));
    assert_non_rom_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_STALE_STATE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_STALE_PREFETCH_STATE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_STALE_PREFETCH_STATE_POST_FIRST_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_STALE_STATE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_SECOND_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_STALE_PREFETCH_STATE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_STALE_PREFETCH_STATE_POST_SECOND_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_STALE_STATE_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_STALE_PREFETCH_STATE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_STALE_PREFETCH_STATE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_STALE_PREFETCH_STATE_POST_THIRD_FALLTHROUGH_PREFETCH_STATE,
            },
        ],
    );
}

pub(in super::super::super) fn assert_thumb_prefetch_queue_capacity_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_PREFETCH_CAPACITY_BASELINE_CYCLE_COUNTS,
        THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_PREFETCH_CAPACITY_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_SOURCE_OPCODE_BITS,
        THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 8)));
    assert_non_rom_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_PREFETCH_CAPACITY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_PREFETCH_CAPACITY_POST_FIRST_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_PREFETCH_CAPACITY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_SECOND_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_PREFETCH_CAPACITY_POST_SECOND_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_PREFETCH_CAPACITY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_PREFETCH_CAPACITY_POST_THIRD_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_PREFETCH_CAPACITY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FOURTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_PREFETCH_CAPACITY_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_PREFETCH_CAPACITY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FIFTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_PREFETCH_CAPACITY_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_PREFETCH_CAPACITY_SIXTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_SIXTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[6],
                register_expectation: THUMB_SIXTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_PREFETCH_CAPACITY_POST_SIXTH_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_PREFETCH_CAPACITY_SEVENTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_SEVENTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[7],
                register_expectation: THUMB_SEVENTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: THUMB_PREFETCH_CAPACITY_POST_SEVENTH_FALLTHROUGH_PREFETCH_STATE,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[8],
                register_expectation: THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[9],
                register_expectation: THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_PREFETCH_CAPACITY_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}
