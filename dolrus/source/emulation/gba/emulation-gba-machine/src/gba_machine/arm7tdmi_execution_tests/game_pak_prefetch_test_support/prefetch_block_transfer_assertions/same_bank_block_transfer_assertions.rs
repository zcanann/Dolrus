use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::prefetch_scenarios::RegisterExpectation;

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation, assert_register_expectations,
};
use super::shared_block_transfer_assertion_support::*;

const ARM_SPECIAL_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 3] = [13, 4, 4];
const ARM_SPECIAL_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [11, 1, 1];
const ARM_SPECIAL_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 3] = [14, 4, 4];
const ARM_SPECIAL_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [12, 1, 1];
const ARM_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 5] = [22, 4, 4, 4, 4];
const ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [20, 1, 1, 1, 1];
const ARM_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [13, 4, 4, 4, 4, 4];
const ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [11, 1, 1, 1, 4, 4];
const ARM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [14, 4, 4, 4, 4, 4];
const ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [12, 1, 1, 1, 2, 4];
const THUMB_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [20, 2, 2, 2, 2, 2];
const THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [18, 1, 1, 1, 1, 1];
const THUMB_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [11, 2, 2, 2, 2, 2];
const THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [9, 1, 1, 1, 1, 1];
const THUMB_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [12, 2, 2, 2, 2, 2];
const THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [10, 1, 1, 1, 1, 1];

const ARM_SAME_BANK_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_001C,
}];
const ARM_SAME_BANK_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    RegisterExpectation {
        register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        value: 0x0800_0020,
    },
];
const ARM_SAME_BANK_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0020,
}];
const THUMB_SAME_BANK_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0010,
}];
const THUMB_SAME_BANK_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    RegisterExpectation {
        register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        value: 0x0800_0010,
    },
];
const THUMB_SAME_BANK_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0010,
}];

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

pub(in super::super::super) fn assert_arm_empty_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        ARM_EMPTY_STORE_MULTIPLE_OPCODE_BITS,
        ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x0800_000C);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 8)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R1_OPCODE_BITS,
                cycle_count: ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 6)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R2_OPCODE_BITS,
                cycle_count: ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_000C,
                opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
                cycle_count: ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0010, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_0010,
                opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
                cycle_count: ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_SAME_BANK_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_arm_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        ARM_STORE_MULTIPLE_OPCODE_BITS,
        ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x1111_1111);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_SECOND_WORD_ADDRESS, 0x2222_2222);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_LAST_WORD_ADDRESS, 0x7777_7777);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 6)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R1_OPCODE_BITS,
                cycle_count: ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R2_OPCODE_BITS,
                cycle_count: ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_000C,
                opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
                cycle_count: ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_0010,
                opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
                cycle_count: ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_0014,
                opcode_bits: ARM_MOVE_R5_OPCODE_BITS,
                cycle_count: ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: ARM_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_SAME_BANK_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_arm_special_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_SPECIAL_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_SPECIAL_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        0xE8E0_603E,
        ARM_SPECIAL_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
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
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 6)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R1_OPCODE_BITS,
                cycle_count: ARM_SPECIAL_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R2_OPCODE_BITS,
                cycle_count: ARM_SPECIAL_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_IWRAM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 2)),
            },
        ],
    );
}

pub(in super::super::super) fn assert_arm_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &ARM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 7)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R8_OPCODE_BITS,
                cycle_count: ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R8_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 5)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R9_OPCODE_BITS,
                cycle_count: ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R9_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 3)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_000C,
                opcode_bits: ARM_MOVE_R10_OPCODE_BITS,
                cycle_count: ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R10_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0010, 1)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_0010,
                opcode_bits: ARM_MOVE_R11_OPCODE_BITS,
                cycle_count: ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R11_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_0014,
                opcode_bits: ARM_MOVE_R12_OPCODE_BITS,
                cycle_count: ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: ARM_R12_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_SAME_BANK_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super::super) fn assert_arm_special_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_SPECIAL_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_SPECIAL_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        0xE8F0_7F00,
        ARM_SPECIAL_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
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
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 7)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R8_OPCODE_BITS,
                cycle_count: ARM_SPECIAL_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R8_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 5)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R9_OPCODE_BITS,
                cycle_count: ARM_SPECIAL_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R9_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_IWRAM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 3)),
            },
        ],
    );
}

pub(in super::super::super) fn assert_thumb_empty_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_EMPTY_STORE_MULTIPLE_OPCODE_BITS,
        THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x0800_0006);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 8)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R2_OPCODE_BITS,
                cycle_count: THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 7)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
                cycle_count: THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0006, 6)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_0006,
                opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
                cycle_count: THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 5)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_0008,
                opcode_bits: THUMB_MOVE_R5_OPCODE_BITS,
                cycle_count: THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000A, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_000A,
                opcode_bits: THUMB_MOVE_R6_OPCODE_BITS,
                cycle_count: THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_R6_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_SAME_BANK_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 3)),
            },
        ],
    );
}

pub(in super::super::super) fn assert_thumb_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_STORE_MULTIPLE_OPCODE_BITS,
        THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x1111_1111);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_SECOND_WORD_ADDRESS, 0x2222_2222);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_LAST_WORD_ADDRESS, 0x7777_7777);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 6)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R1_OPCODE_BITS,
                cycle_count: THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 5)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R2_OPCODE_BITS,
                cycle_count: THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0006, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_0006,
                opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
                cycle_count: THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 3)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_0008,
                opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
                cycle_count: THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000A, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_000A,
                opcode_bits: THUMB_MOVE_R5_OPCODE_BITS,
                cycle_count: THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_SAME_BANK_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 1)),
            },
        ],
    );
}

pub(in super::super::super) fn assert_thumb_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_LOAD_MULTIPLE_OPCODE_BITS,
        THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 7)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[0],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 6)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[2],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0006, 5)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_0006,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[4],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_0008,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[6],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000A, 3)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: 0x0800_000A,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[7],
                additional_register_expectations: &THUMB_SAME_BANK_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 2)),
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
