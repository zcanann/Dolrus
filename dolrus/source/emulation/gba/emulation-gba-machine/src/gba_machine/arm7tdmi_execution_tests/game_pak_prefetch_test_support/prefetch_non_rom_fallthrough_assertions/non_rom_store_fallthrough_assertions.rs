use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts};
use super::shared_non_rom_fallthrough_assertion_support::{
    ARM_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS, ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS, ARM_FIRST_FALLTHROUGH_OPCODE_BITS,
    ARM_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS, ARM_SECOND_FALLTHROUGH_OPCODE_BITS, ARM_SOURCE_INSTRUCTION_ADDRESS, ARM_STORE_SOURCE_OPCODE_BITS,
    BASELINE_WAITCNT, FIRST_FALLTHROUGH_REGISTER_EXPECTATION, NO_ADDITIONAL_REGISTER_EXPECTATIONS, NonRomFallthroughStepExpectation, PREFETCHED_WAITCNT,
    SECOND_FALLTHROUGH_REGISTER_EXPECTATION, THUMB_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS, THUMB_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
    THUMB_FIRST_FALLTHROUGH_OPCODE_BITS, THUMB_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS, THUMB_SECOND_FALLTHROUGH_OPCODE_BITS, THUMB_SOURCE_INSTRUCTION_ADDRESS,
    THUMB_STORE_SOURCE_OPCODE_BITS, THUMB_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS, THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
    THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION, assert_non_rom_fallthrough_steps,
};

const ARM_NON_ROM_STORE_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 3] = [7, 4, 4];
const ARM_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [6, 2, 4];
const THUMB_NON_ROM_STORE_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 4] = [5, 2, 2, 2];
const THUMB_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 4] = [4, 1, 2, 2];

const ARM_NON_ROM_STORE_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 1));
const THUMB_NON_ROM_STORE_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 1));

pub(in super::super::super) fn assert_arm_non_rom_store_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_NON_ROM_STORE_FALLTHROUGH_BASELINE_CYCLE_COUNTS,
        ARM_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_SOURCE_INSTRUCTION_ADDRESS,
        ARM_STORE_SOURCE_OPCODE_BITS,
        ARM_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_NON_ROM_STORE_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE);
    assert_non_rom_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            NonRomFallthroughStepExpectation {
                instruction_address: ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_FIRST_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: ARM_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_SECOND_FALLTHROUGH_OPCODE_BITS,
                cycle_count: ARM_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_thumb_non_rom_store_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_NON_ROM_STORE_FALLTHROUGH_BASELINE_CYCLE_COUNTS,
        THUMB_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_STORE_SOURCE_OPCODE_BITS,
        THUMB_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_STORE_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE);
    assert_non_rom_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_SECOND_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            NonRomFallthroughStepExpectation {
                instruction_address: THUMB_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
                cycle_count: THUMB_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}
