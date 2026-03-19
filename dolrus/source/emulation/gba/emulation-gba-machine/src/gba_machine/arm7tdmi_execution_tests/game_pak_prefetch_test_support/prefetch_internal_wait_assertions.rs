use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::prefetch_assertion_support::{assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation};
use super::prefetch_scenarios::RegisterExpectation;

const BASELINE_WAITCNT: u16 = 0x0414;
const PREFETCHED_WAITCNT: u16 = 0x4414;

const ARM_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const ARM_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0008;

const ARM_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;
const ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;

const ARM_REGISTER_SHIFT_OPCODE_BITS: u32 = 0xE1A0_1210;
const ARM_MULTIPLY_OPCODE_BITS: u32 = 0xE001_0392;
const ARM_MOVE_R1_OPCODE_BITS: u32 = 0xE3A0_1001;
const ARM_MOVE_R2_OPCODE_BITS: u32 = 0xE3A0_2002;
const ARM_MOVE_R3_OPCODE_BITS: u32 = 0xE3A0_3003;
const ARM_MOVE_R4_OPCODE_BITS: u32 = 0xE3A0_4004;
const ARM_MOVE_R5_OPCODE_BITS: u32 = 0xE3A0_5005;

const ARM_REGISTER_SHIFT_BASELINE_CYCLE_COUNTS: [u32; 2] = [7, 4];
const ARM_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS: [u32; 2] = [6, 2];
const ARM_MULTIPLY_BASELINE_CYCLE_COUNTS: [u32; 3] = [10, 4, 4];
const ARM_MULTIPLY_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [8, 1, 2];
const ARM_ROM0_TO_ROM1_REGISTER_SHIFT_BASELINE_CYCLE_COUNTS: [u32; 2] = [7, 10];
const ARM_ROM0_TO_ROM1_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS: [u32; 2] = [9, 5];
const ARM_ROM0_TO_ROM1_MULTIPLY_BASELINE_CYCLE_COUNTS: [u32; 3] = [10, 10, 10];
const ARM_ROM0_TO_ROM1_MULTIPLY_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [9, 5, 10];
const ARM_ROM1_TO_ROM2_REGISTER_SHIFT_BASELINE_CYCLE_COUNTS: [u32; 2] = [11, 4];
const ARM_ROM1_TO_ROM2_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS: [u32; 2] = [12, 2];
const ARM_ROM1_TO_ROM2_MULTIPLY_BASELINE_CYCLE_COUNTS: [u32; 3] = [14, 4, 4];
const ARM_ROM1_TO_ROM2_MULTIPLY_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [14, 1, 2];

const ARM_REGISTER_SHIFT_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 6 };
const ARM_MULTIPLY_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0x2468_ACF0,
};
const ARM_REGISTER_SHIFT_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 1 };
const ARM_MULTIPLY_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = ARM_MULTIPLY_SOURCE_REGISTER_EXPECTATION;
const ARM_MULTIPLY_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const ARM_ROM0_TO_ROM1_REGISTER_SHIFT_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const ARM_ROM0_TO_ROM1_MULTIPLY_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const ARM_ROM0_TO_ROM1_MULTIPLY_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };

const ARM_REGISTER_SHIFT_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0010,
};
const ARM_MULTIPLY_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0014,
};
const ARM_ROM0_TO_ROM1_REGISTER_SHIFT_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_000C,
};
const ARM_ROM0_TO_ROM1_MULTIPLY_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_0010,
};
const ARM_ROM1_TO_ROM2_REGISTER_SHIFT_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000C,
};
const ARM_ROM1_TO_ROM2_MULTIPLY_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_0010,
};

pub(in super::super) fn assert_arm_register_shift_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_REGISTER_SHIFT_BASELINE_CYCLE_COUNTS,
        ARM_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_SOURCE_INSTRUCTION_ADDRESS,
        ARM_REGISTER_SHIFT_OPCODE_BITS,
        ARM_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_REGISTER_SHIFT_SOURCE_REGISTER_EXPECTATION);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_MOVE_R1_OPCODE_BITS,
        ARM_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_REGISTER_SHIFT_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_REGISTER_SHIFT_FINAL_PROGRAM_COUNTER_EXPECTATION);
}

pub(in super::super) fn assert_arm_multiply_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_MULTIPLY_BASELINE_CYCLE_COUNTS,
        ARM_MULTIPLY_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_SOURCE_INSTRUCTION_ADDRESS,
        ARM_MULTIPLY_OPCODE_BITS,
        ARM_MULTIPLY_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_MULTIPLY_SOURCE_REGISTER_EXPECTATION);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_MOVE_R2_OPCODE_BITS,
        ARM_MULTIPLY_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_MULTIPLY_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_MOVE_R3_OPCODE_BITS,
        ARM_MULTIPLY_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, ARM_MULTIPLY_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_MULTIPLY_FINAL_PROGRAM_COUNTER_EXPECTATION);
}

pub(in super::super) fn assert_arm_rom0_to_rom1_register_shift_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM0_TO_ROM1_REGISTER_SHIFT_BASELINE_CYCLE_COUNTS,
        ARM_ROM0_TO_ROM1_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS,
        ARM_REGISTER_SHIFT_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_REGISTER_SHIFT_SOURCE_REGISTER_EXPECTATION);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_MOVE_R3_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_ROM0_TO_ROM1_REGISTER_SHIFT_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_ROM0_TO_ROM1_REGISTER_SHIFT_FINAL_PROGRAM_COUNTER_EXPECTATION);
}

pub(in super::super) fn assert_arm_rom0_to_rom1_multiply_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM0_TO_ROM1_MULTIPLY_BASELINE_CYCLE_COUNTS,
        ARM_ROM0_TO_ROM1_MULTIPLY_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS,
        ARM_MULTIPLY_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_MULTIPLY_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_MULTIPLY_SOURCE_REGISTER_EXPECTATION);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_MOVE_R4_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_MULTIPLY_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_ROM0_TO_ROM1_MULTIPLY_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_MOVE_R5_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_MULTIPLY_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, ARM_ROM0_TO_ROM1_MULTIPLY_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_ROM0_TO_ROM1_MULTIPLY_FINAL_PROGRAM_COUNTER_EXPECTATION);
}

pub(in super::super) fn assert_arm_rom1_to_rom2_register_shift_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_REGISTER_SHIFT_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
        ARM_REGISTER_SHIFT_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_REGISTER_SHIFT_SOURCE_REGISTER_EXPECTATION);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_MOVE_R3_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_REGISTER_SHIFT_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_ROM0_TO_ROM1_REGISTER_SHIFT_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_ROM1_TO_ROM2_REGISTER_SHIFT_FINAL_PROGRAM_COUNTER_EXPECTATION);
}

pub(in super::super) fn assert_arm_rom1_to_rom2_multiply_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_MULTIPLY_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_MULTIPLY_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
        ARM_MULTIPLY_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_MULTIPLY_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_MULTIPLY_SOURCE_REGISTER_EXPECTATION);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_MOVE_R4_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_MULTIPLY_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_ROM0_TO_ROM1_MULTIPLY_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_MOVE_R5_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_MULTIPLY_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, ARM_ROM0_TO_ROM1_MULTIPLY_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_ROM1_TO_ROM2_MULTIPLY_FINAL_PROGRAM_COUNTER_EXPECTATION);
}
