use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::super::GbaMachine;
use super::super::prefetch_scenarios::RegisterExpectation;
use super::shared_literal_load_assertion_support::{
    ARM_BOUNDARY_FIRST_FALLTHROUGH_OPCODE_BITS, ARM_BOUNDARY_LITERAL_LOAD_OPCODE_BITS, ARM_BOUNDARY_SECOND_FALLTHROUGH_OPCODE_BITS,
    ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION, ARM_LITERAL_LOAD_REGISTER_EXPECTATION, ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION, LiteralLoadStepExpectation,
    NO_ADDITIONAL_REGISTER_EXPECTATIONS, PREFETCHED_WAITCNT, THUMB_BOUNDARY_FIRST_FALLTHROUGH_OPCODE_BITS, THUMB_BOUNDARY_FOURTH_FALLTHROUGH_OPCODE_BITS,
    THUMB_BOUNDARY_LITERAL_LOAD_OPCODE_BITS, THUMB_BOUNDARY_SECOND_FALLTHROUGH_OPCODE_BITS, THUMB_BOUNDARY_THIRD_FALLTHROUGH_OPCODE_BITS,
    THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION, THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION, THUMB_LITERAL_LOAD_REGISTER_EXPECTATION,
    THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION, assert_literal_load_prefetch_cycle_counts,
    assert_literal_load_steps,
};

const ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS: [u32; 3] = [17, 10, 10];
const THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS: [u32; 5] = [15, 2, 5, 5, 5];

const ARM_ROM0_TO_ROM1_LITERAL_LOAD_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;
const THUMB_ROM0_TO_ROM1_LITERAL_LOAD_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFE;
const THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0002;
const THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;

const ARM_ROM0_TO_ROM1_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_0010,
};
const THUMB_ROM0_TO_ROM1_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_000A,
};

const ARM_ROM0_TO_ROM1_FINAL_STEP_ADDITIONAL_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [ARM_ROM0_TO_ROM1_FINAL_PROGRAM_COUNTER_EXPECTATION];
const THUMB_ROM0_TO_ROM1_FINAL_STEP_ADDITIONAL_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [THUMB_ROM0_TO_ROM1_FINAL_PROGRAM_COUNTER_EXPECTATION];

const ARM_ROM0_TO_ROM1_LITERAL_LOAD_STEPS: [LiteralLoadStepExpectation<'static>; 3] = [
    LiteralLoadStepExpectation {
        instruction_address: ARM_ROM0_TO_ROM1_LITERAL_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits: ARM_BOUNDARY_LITERAL_LOAD_OPCODE_BITS,
        cycle_count: ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[0],
        register_expectation: ARM_LITERAL_LOAD_REGISTER_EXPECTATION,
        additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
    LiteralLoadStepExpectation {
        instruction_address: ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        opcode_bits: ARM_BOUNDARY_FIRST_FALLTHROUGH_OPCODE_BITS,
        cycle_count: ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[1],
        register_expectation: ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
        additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
    LiteralLoadStepExpectation {
        instruction_address: ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        opcode_bits: ARM_BOUNDARY_SECOND_FALLTHROUGH_OPCODE_BITS,
        cycle_count: ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[2],
        register_expectation: ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
        additional_register_expectations: &ARM_ROM0_TO_ROM1_FINAL_STEP_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
];

const THUMB_ROM0_TO_ROM1_LITERAL_LOAD_STEPS: [LiteralLoadStepExpectation<'static>; 5] = [
    LiteralLoadStepExpectation {
        instruction_address: THUMB_ROM0_TO_ROM1_LITERAL_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits: THUMB_BOUNDARY_LITERAL_LOAD_OPCODE_BITS,
        cycle_count: THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[0],
        register_expectation: THUMB_LITERAL_LOAD_REGISTER_EXPECTATION,
        additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
    LiteralLoadStepExpectation {
        instruction_address: THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        opcode_bits: THUMB_BOUNDARY_FIRST_FALLTHROUGH_OPCODE_BITS,
        cycle_count: THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[1],
        register_expectation: THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
        additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
    LiteralLoadStepExpectation {
        instruction_address: THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        opcode_bits: THUMB_BOUNDARY_SECOND_FALLTHROUGH_OPCODE_BITS,
        cycle_count: THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[2],
        register_expectation: THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
        additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
    LiteralLoadStepExpectation {
        instruction_address: THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        opcode_bits: THUMB_BOUNDARY_THIRD_FALLTHROUGH_OPCODE_BITS,
        cycle_count: THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[3],
        register_expectation: THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION,
        additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
    LiteralLoadStepExpectation {
        instruction_address: THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        opcode_bits: THUMB_BOUNDARY_FOURTH_FALLTHROUGH_OPCODE_BITS,
        cycle_count: THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[4],
        register_expectation: THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION,
        additional_register_expectations: &THUMB_ROM0_TO_ROM1_FINAL_STEP_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
];

pub(in super::super::super) fn assert_arm_rom0_to_rom1_literal_load_prefetch_barrier_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_literal_load_prefetch_cycle_counts(
        build_machine,
        ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS,
        ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);
    assert_literal_load_steps(&mut prefetched_machine, ArmExecutionMode::Arm, &ARM_ROM0_TO_ROM1_LITERAL_LOAD_STEPS);
}

pub(in super::super::super) fn assert_thumb_rom0_to_rom1_literal_load_prefetch_barrier_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_literal_load_prefetch_cycle_counts(
        build_machine,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);
    assert_literal_load_steps(&mut prefetched_machine, ArmExecutionMode::Thumb, &THUMB_ROM0_TO_ROM1_LITERAL_LOAD_STEPS);
}
