use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectations,
};
use super::shared_block_transfer_assertion_support::*;

pub(in super::super::super) fn assert_arm_iwram_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        IWRAM_BASELINE_WAITCNT,
        IWRAM_PREFETCHED_WAITCNT,
        ARM_IWRAM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(IWRAM_PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        ARM_IWRAM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &ARM_IWRAM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 1)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
                cycle_count: ARM_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
                cycle_count: ARM_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_IWRAM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_thumb_iwram_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        IWRAM_BASELINE_WAITCNT,
        IWRAM_PREFETCHED_WAITCNT,
        THUMB_IWRAM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(IWRAM_PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_IWRAM_LOAD_MULTIPLE_OPCODE_BITS,
        THUMB_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &THUMB_IWRAM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 1)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
                cycle_count: THUMB_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
                cycle_count: THUMB_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_IWRAM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}
