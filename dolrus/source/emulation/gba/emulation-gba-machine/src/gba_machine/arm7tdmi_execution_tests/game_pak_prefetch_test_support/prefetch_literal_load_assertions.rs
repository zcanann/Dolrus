use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation,
};
use super::prefetch_scenarios::RegisterExpectation;

const BASELINE_WAITCNT: u16 = 0x0414;
const PREFETCHED_WAITCNT: u16 = 0x4414;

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

const ARM_NON_ROM_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0x1234_5678,
};
const ARM_NON_BOUNDARY_LITERAL_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0x1234_5678,
};
const THUMB_NON_ROM_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
const THUMB_NON_BOUNDARY_LITERAL_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
const ARM_NON_BOUNDARY_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0010,
};
const THUMB_NON_BOUNDARY_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0008,
};
const FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };

const ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS: [u32; 3] = [17, 10, 10];
const THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS: [u32; 5] = [15, 2, 5, 5, 5];
const ARM_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS: [u32; 3] = [21, 4, 4];
const THUMB_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS: [u32; 5] = [16, 5, 2, 2, 2];

const ARM_ROM0_TO_ROM1_LITERAL_LOAD_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;
const THUMB_ROM0_TO_ROM1_LITERAL_LOAD_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFE;
const THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0002;
const THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;
const ARM_ROM1_TO_ROM2_LITERAL_LOAD_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;
const THUMB_ROM1_TO_ROM2_LITERAL_LOAD_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const THUMB_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFE;
const THUMB_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const THUMB_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0002;
const THUMB_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;

const ARM_ROM0_TO_ROM1_LITERAL_LOAD_OPCODE_BITS: u32 = 0xE59F_1004;
const ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_2002;
const ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_3003;
const THUMB_ROM0_TO_ROM1_LITERAL_LOAD_OPCODE_BITS: u32 = 0x0000_4902;
const THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_0000;
const THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2202;
const THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2303;
const THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2404;

const ARM_LITERAL_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0x1234_5678,
};
const ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
const ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const THUMB_LITERAL_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
const THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = THUMB_LITERAL_LOAD_REGISTER_EXPECTATION;
const THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
const THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const ARM_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_0010,
};
const THUMB_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_000A,
};
const ARM_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_0010,
};
const THUMB_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000A,
};

pub(in super::super) fn assert_arm_literal_load_prefetch_penalty_behavior(
    build_non_rom_machine: fn(u16) -> GbaMachine,
    build_literal_load_machine: fn(u16) -> GbaMachine,
) {
    let mut non_rom_machine = build_non_rom_machine(BASELINE_WAITCNT);

    assert_next_instruction_step(
        &mut non_rom_machine,
        ArmExecutionMode::Arm,
        ARM_NON_ROM_LOAD_INSTRUCTION_ADDRESS,
        ARM_NON_ROM_LOAD_OPCODE_BITS,
        ARM_NON_ROM_LOAD_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&non_rom_machine, ARM_NON_ROM_LOAD_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&non_rom_machine, None);

    assert_next_instruction_step(
        &mut non_rom_machine,
        ArmExecutionMode::Arm,
        ARM_NON_ROM_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_NON_ROM_LOAD_FALLTHROUGH_OPCODE_BITS,
        ARM_NON_ROM_LOAD_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&non_rom_machine, FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&non_rom_machine, ARM_NON_BOUNDARY_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&non_rom_machine, None);

    let mut literal_load_machine = build_literal_load_machine(BASELINE_WAITCNT);

    assert_next_instruction_step(
        &mut literal_load_machine,
        ArmExecutionMode::Arm,
        ARM_LITERAL_LOAD_INSTRUCTION_ADDRESS,
        ARM_LITERAL_LOAD_OPCODE_BITS,
        ARM_LITERAL_LOAD_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&literal_load_machine, ARM_NON_BOUNDARY_LITERAL_LOAD_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&literal_load_machine, None);

    assert_next_instruction_step(
        &mut literal_load_machine,
        ArmExecutionMode::Arm,
        ARM_LITERAL_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_LITERAL_LOAD_FALLTHROUGH_OPCODE_BITS,
        ARM_LITERAL_LOAD_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&literal_load_machine, FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&literal_load_machine, ARM_NON_BOUNDARY_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&literal_load_machine, None);
}

pub(in super::super) fn assert_thumb_literal_load_prefetch_penalty_behavior(
    build_non_rom_machine: fn(u16) -> GbaMachine,
    build_literal_load_machine: fn(u16) -> GbaMachine,
) {
    let mut non_rom_machine = build_non_rom_machine(BASELINE_WAITCNT);

    assert_next_instruction_step(
        &mut non_rom_machine,
        ArmExecutionMode::Thumb,
        THUMB_NON_ROM_LOAD_INSTRUCTION_ADDRESS,
        THUMB_NON_ROM_LOAD_OPCODE_BITS,
        THUMB_NON_ROM_LOAD_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&non_rom_machine, THUMB_NON_ROM_LOAD_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&non_rom_machine, None);

    assert_next_instruction_step(
        &mut non_rom_machine,
        ArmExecutionMode::Thumb,
        THUMB_NON_ROM_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_NON_ROM_LOAD_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_LOAD_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&non_rom_machine, FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&non_rom_machine, THUMB_NON_BOUNDARY_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&non_rom_machine, None);

    let mut literal_load_machine = build_literal_load_machine(BASELINE_WAITCNT);

    assert_next_instruction_step(
        &mut literal_load_machine,
        ArmExecutionMode::Thumb,
        THUMB_LITERAL_LOAD_INSTRUCTION_ADDRESS,
        THUMB_LITERAL_LOAD_OPCODE_BITS,
        THUMB_LITERAL_LOAD_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&literal_load_machine, THUMB_NON_BOUNDARY_LITERAL_LOAD_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&literal_load_machine, None);

    assert_next_instruction_step(
        &mut literal_load_machine,
        ArmExecutionMode::Thumb,
        THUMB_LITERAL_LOAD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_LITERAL_LOAD_FALLTHROUGH_OPCODE_BITS,
        THUMB_LITERAL_LOAD_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&literal_load_machine, FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&literal_load_machine, THUMB_NON_BOUNDARY_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&literal_load_machine, None);
}

pub(in super::super) fn assert_arm_rom0_to_rom1_literal_load_prefetch_barrier_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS,
        ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_LITERAL_LOAD_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_LITERAL_LOAD_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_LITERAL_LOAD_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_thumb_rom0_to_rom1_literal_load_prefetch_barrier_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_LITERAL_LOAD_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, THUMB_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_arm_rom1_to_rom2_literal_load_prefetch_barrier_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_LITERAL_LOAD_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_LITERAL_LOAD_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_LITERAL_LOAD_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_thumb_rom1_to_rom2_literal_load_prefetch_barrier_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS,
        THUMB_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_LITERAL_LOAD_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_LITERAL_LOAD_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_LITERAL_LOAD_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_LITERAL_LOAD_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, THUMB_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}
