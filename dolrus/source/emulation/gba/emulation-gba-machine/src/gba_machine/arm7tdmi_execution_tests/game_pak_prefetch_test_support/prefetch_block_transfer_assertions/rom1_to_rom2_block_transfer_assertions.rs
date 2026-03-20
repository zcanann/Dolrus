use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation, assert_register_expectations,
};
use super::super::prefetch_scenarios::RegisterExpectation;
use super::shared_block_transfer_assertion_support::*;

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_empty_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_EMPTY_STORE_MULTIPLE_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x0C00_0002);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 8)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R2_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 7)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0002, 6)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 5)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R5_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0006, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R6_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_R6_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0008, 3)),
            },
        ],
    );
}

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_STORE_MULTIPLE_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x1111_1111);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_SECOND_WORD_ADDRESS, 0x2222_2222);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_LAST_WORD_ADDRESS, 0x7777_7777);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 3)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R1_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R2_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0002, 1)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R5_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_empty_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        ARM_EMPTY_STORE_MULTIPLE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x0C00_0004);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 8)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R1_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 6)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R2_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0008, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        ARM_STORE_MULTIPLE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x1111_1111);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_SECOND_WORD_ADDRESS, 0x2222_2222);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_LAST_WORD_ADDRESS, 0x7777_7777);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R1_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R2_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R5_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: ARM_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_special_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0xE8E0_603E,
        ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, SUPERVISOR_STACK_POINTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, SUPERVISOR_LINK_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x1111_1111);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_SECOND_WORD_ADDRESS, 0x2222_2222);
    assert_memory_word(
        &prefetched_machine,
        BLOCK_TRANSFER_SECOND_TO_LAST_WORD_ADDRESS,
        SYSTEM_STACK_POINTER_EXPECTATION.value,
    );
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_LAST_WORD_ADDRESS, SYSTEM_LINK_REGISTER_EXPECTATION.value);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R1_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R2_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R5_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: ARM_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_ROM1_TO_ROM2_SPECIAL_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &ARM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R8_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R8_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R9_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R9_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R10_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R10_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R11_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R11_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R12_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: ARM_R12_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_special_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        0xE8F0_7F00,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[0]);
    assert_register_expectation(
        &prefetched_machine,
        RegisterExpectation {
            register_index: 8,
            value: 0x1111_1111,
        },
    );
    assert_register_expectation(
        &prefetched_machine,
        RegisterExpectation {
            register_index: 9,
            value: 0x2222_2222,
        },
    );
    assert_register_expectation(
        &prefetched_machine,
        RegisterExpectation {
            register_index: 10,
            value: 0x3333_3333,
        },
    );
    assert_register_expectation(
        &prefetched_machine,
        RegisterExpectation {
            register_index: 11,
            value: 0x4444_4444,
        },
    );
    assert_register_expectation(
        &prefetched_machine,
        RegisterExpectation {
            register_index: 12,
            value: 0x5555_5555,
        },
    );
    assert_register_expectation(&prefetched_machine, SUPERVISOR_STACK_POINTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, SUPERVISOR_LINK_REGISTER_EXPECTATION);
    assert_system_bank_register_expectations(
        &mut prefetched_machine,
        &[
            SYSTEM_STACK_POINTER_EXPECTATION,
            SYSTEM_LINK_REGISTER_EXPECTATION,
        ],
    );
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R8_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R8_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R9_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R9_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R10_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R10_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R11_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R11_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R12_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: ARM_R12_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_LOAD_MULTIPLE_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 4)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[0],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 3)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[2],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0002, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[4],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 1)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[6],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[7],
                additional_register_expectations: &THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}
