use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::super::GbaMachine;
use super::super::prefetch_scenarios::RegisterExpectation;
use super::shared_literal_load_assertion_support::{
    ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION, ARM_LITERAL_LOAD_REGISTER_EXPECTATION, BASELINE_WAITCNT, LiteralLoadStepExpectation,
    NO_ADDITIONAL_REGISTER_EXPECTATIONS, THUMB_LITERAL_LOAD_REGISTER_EXPECTATION, THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION, assert_literal_load_steps,
};

const ARM_NON_ROM_LOAD_CYCLE_COUNTS: [u32; 2] = [13, 4];
const ARM_LITERAL_LOAD_CYCLE_COUNTS: [u32; 2] = [15, 4];
const THUMB_NON_ROM_LOAD_CYCLE_COUNTS: [u32; 2] = [11, 2];
const THUMB_LITERAL_LOAD_CYCLE_COUNTS: [u32; 2] = [13, 2];

const ARM_NON_ROM_LOAD_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const ARM_NON_ROM_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const ARM_LITERAL_LOAD_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const ARM_LITERAL_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const THUMB_NON_ROM_LOAD_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const THUMB_NON_ROM_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
const THUMB_LITERAL_LOAD_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const THUMB_LITERAL_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;

const ARM_NON_ROM_LOAD_OPCODE_BITS: u32 = 0xE590_1000;
const ARM_NON_ROM_LOAD_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_2002;
const ARM_LITERAL_LOAD_OPCODE_BITS: u32 = 0xE59F_1000;
const ARM_LITERAL_LOAD_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_2002;
const THUMB_NON_ROM_LOAD_OPCODE_BITS: u32 = 0x0000_6801;
const THUMB_NON_ROM_LOAD_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2202;
const THUMB_LITERAL_LOAD_OPCODE_BITS: u32 = 0x0000_4901;
const THUMB_LITERAL_LOAD_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2202;

const ARM_NON_BOUNDARY_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0010,
};
const THUMB_NON_BOUNDARY_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0008,
};

const ARM_NON_BOUNDARY_FINAL_STEP_ADDITIONAL_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [ARM_NON_BOUNDARY_FINAL_PROGRAM_COUNTER_EXPECTATION];
const THUMB_NON_BOUNDARY_FINAL_STEP_ADDITIONAL_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [THUMB_NON_BOUNDARY_FINAL_PROGRAM_COUNTER_EXPECTATION];

const ARM_NON_ROM_LOAD_STEPS: [LiteralLoadStepExpectation<'static>; 2] = [
    LiteralLoadStepExpectation {
        instruction_address: ARM_NON_ROM_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits: ARM_NON_ROM_LOAD_OPCODE_BITS,
        cycle_count: ARM_NON_ROM_LOAD_CYCLE_COUNTS[0],
        register_expectation: ARM_LITERAL_LOAD_REGISTER_EXPECTATION,
        additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
    LiteralLoadStepExpectation {
        instruction_address: ARM_NON_ROM_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        opcode_bits: ARM_NON_ROM_LOAD_FALLTHROUGH_OPCODE_BITS,
        cycle_count: ARM_NON_ROM_LOAD_CYCLE_COUNTS[1],
        register_expectation: ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
        additional_register_expectations: &ARM_NON_BOUNDARY_FINAL_STEP_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
];

const ARM_LITERAL_LOAD_STEPS: [LiteralLoadStepExpectation<'static>; 2] = [
    LiteralLoadStepExpectation {
        instruction_address: ARM_LITERAL_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits: ARM_LITERAL_LOAD_OPCODE_BITS,
        cycle_count: ARM_LITERAL_LOAD_CYCLE_COUNTS[0],
        register_expectation: ARM_LITERAL_LOAD_REGISTER_EXPECTATION,
        additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
    LiteralLoadStepExpectation {
        instruction_address: ARM_LITERAL_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        opcode_bits: ARM_LITERAL_LOAD_FALLTHROUGH_OPCODE_BITS,
        cycle_count: ARM_LITERAL_LOAD_CYCLE_COUNTS[1],
        register_expectation: ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION,
        additional_register_expectations: &ARM_NON_BOUNDARY_FINAL_STEP_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
];

const THUMB_NON_ROM_LOAD_STEPS: [LiteralLoadStepExpectation<'static>; 2] = [
    LiteralLoadStepExpectation {
        instruction_address: THUMB_NON_ROM_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits: THUMB_NON_ROM_LOAD_OPCODE_BITS,
        cycle_count: THUMB_NON_ROM_LOAD_CYCLE_COUNTS[0],
        register_expectation: THUMB_LITERAL_LOAD_REGISTER_EXPECTATION,
        additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
    LiteralLoadStepExpectation {
        instruction_address: THUMB_NON_ROM_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        opcode_bits: THUMB_NON_ROM_LOAD_FALLTHROUGH_OPCODE_BITS,
        cycle_count: THUMB_NON_ROM_LOAD_CYCLE_COUNTS[1],
        register_expectation: THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
        additional_register_expectations: &THUMB_NON_BOUNDARY_FINAL_STEP_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
];

const THUMB_LITERAL_LOAD_STEPS: [LiteralLoadStepExpectation<'static>; 2] = [
    LiteralLoadStepExpectation {
        instruction_address: THUMB_LITERAL_LOAD_INSTRUCTION_ADDRESS,
        opcode_bits: THUMB_LITERAL_LOAD_OPCODE_BITS,
        cycle_count: THUMB_LITERAL_LOAD_CYCLE_COUNTS[0],
        register_expectation: THUMB_LITERAL_LOAD_REGISTER_EXPECTATION,
        additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
    LiteralLoadStepExpectation {
        instruction_address: THUMB_LITERAL_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        opcode_bits: THUMB_LITERAL_LOAD_FALLTHROUGH_OPCODE_BITS,
        cycle_count: THUMB_LITERAL_LOAD_CYCLE_COUNTS[1],
        register_expectation: THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION,
        additional_register_expectations: &THUMB_NON_BOUNDARY_FINAL_STEP_ADDITIONAL_REGISTER_EXPECTATIONS,
        prefetch_state: None,
    },
];

pub(in super::super::super) fn assert_arm_literal_load_prefetch_penalty_behavior(
    build_non_rom_machine: fn(u16) -> GbaMachine,
    build_literal_load_machine: fn(u16) -> GbaMachine,
) {
    let mut non_rom_machine = build_non_rom_machine(BASELINE_WAITCNT);
    assert_literal_load_steps(&mut non_rom_machine, ArmExecutionMode::Arm, &ARM_NON_ROM_LOAD_STEPS);

    let mut literal_load_machine = build_literal_load_machine(BASELINE_WAITCNT);
    assert_literal_load_steps(&mut literal_load_machine, ArmExecutionMode::Arm, &ARM_LITERAL_LOAD_STEPS);
}

pub(in super::super::super) fn assert_thumb_literal_load_prefetch_penalty_behavior(
    build_non_rom_machine: fn(u16) -> GbaMachine,
    build_literal_load_machine: fn(u16) -> GbaMachine,
) {
    let mut non_rom_machine = build_non_rom_machine(BASELINE_WAITCNT);
    assert_literal_load_steps(&mut non_rom_machine, ArmExecutionMode::Thumb, &THUMB_NON_ROM_LOAD_STEPS);

    let mut literal_load_machine = build_literal_load_machine(BASELINE_WAITCNT);
    assert_literal_load_steps(&mut literal_load_machine, ArmExecutionMode::Thumb, &THUMB_LITERAL_LOAD_STEPS);
}
