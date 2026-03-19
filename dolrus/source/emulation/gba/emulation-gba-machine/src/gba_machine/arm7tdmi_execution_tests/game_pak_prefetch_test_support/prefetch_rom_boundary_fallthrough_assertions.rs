use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation,
};
use super::prefetch_scenarios::RegisterExpectation;

const BASELINE_WAITCNT: u16 = 0x0414;
const PREFETCHED_WAITCNT: u16 = 0x4414;

const ARM_ROM0_TO_ROM1_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 5] = [13, 4, 10, 10, 10];
const ARM_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [11, 1, 5, 10, 10];
const ARM_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS: [u32; 5] = [11, 4, 10, 10, 10];
const ARM_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [10, 1, 1, 10, 10];
const THUMB_ROM0_TO_ROM1_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 5] = [11, 2, 5, 5, 5];
const THUMB_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [12, 1, 1, 1, 5];
const THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS: [u32; 6] = [9, 2, 5, 5, 5, 5];
const THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [10, 1, 1, 1, 1, 5];
const ARM_ROM1_TO_ROM2_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 5] = [17, 10, 4, 4, 4];
const ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [19, 1, 4, 4, 4];
const ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS: [u32; 5] = [17, 10, 4, 4, 4];
const ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [8, 1, 1, 1, 1];
const THUMB_ROM1_TO_ROM2_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 5] = [12, 5, 2, 2, 2];
const THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [12, 1, 1, 1, 2];
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS: [u32; 6] = [12, 5, 2, 2, 2, 2];
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [8, 1, 1, 1, 1, 1];

const ARM_ROM0_TO_ROM1_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 3));
const ARM_ROM0_TO_ROM1_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 1));
const ARM_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 2));
const THUMB_ROM0_TO_ROM1_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 3));
const THUMB_ROM0_TO_ROM1_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 2));
const THUMB_ROM0_TO_ROM1_FALLTHROUGH_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0002, 1));
const THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 3));
const THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0002, 2));
const THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0004, 1));
const ARM_ROM1_TO_ROM2_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2));
const ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 6));
const ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 4));
const ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0008, 2));
const THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 3));
const THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 2));
const THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0002, 1));
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 7));
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0002, 6));
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 5));
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0006, 4));
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0008, 3));

const ARM_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
const ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const ARM_ROM0_TO_ROM1_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;
const ARM_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0008;
const THUMB_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFE;
const THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0002;
const THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;
const THUMB_ROM0_TO_ROM1_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0006;
const ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF8;
const ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const ARM_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;
const ARM_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0008;
const THUMB_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const THUMB_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFE;
const THUMB_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const THUMB_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0002;
const THUMB_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;
const THUMB_ROM1_TO_ROM2_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0006;

const ARM_ROM0_TO_ROM1_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
const ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_2002;
const ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_3003;
const ARM_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_4004;
const ARM_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_5005;
const THUMB_ROM0_TO_ROM1_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
const THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2202;
const THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2303;
const THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2404;
const THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2505;
const THUMB_ROM0_TO_ROM1_FIFTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2606;

const SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
const ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
const ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
const THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
const THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
const THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };
const ARM_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_0014,
};
const THUMB_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_000A,
};
const THUMB_SEEDED_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_000C,
};
const ARM_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_0014,
};
const THUMB_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000A,
};
const THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000C,
};

pub(in super::super) fn assert_arm_rom0_to_rom1_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM0_TO_ROM1_FALLTHROUGH_BASELINE_CYCLE_COUNTS,
        ARM_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_SOURCE_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_ROM0_TO_ROM1_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_ROM0_TO_ROM1_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_arm_rom0_to_rom1_seeded_prefetch_queue_extension_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS,
        ARM_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_SOURCE_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 4)));

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        ARM_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE,
    );

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_thumb_rom0_to_rom1_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM0_TO_ROM1_FALLTHROUGH_BASELINE_CYCLE_COUNTS,
        THUMB_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_SOURCE_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_ROM0_TO_ROM1_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_ROM0_TO_ROM1_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_ROM0_TO_ROM1_FALLTHROUGH_POST_SECOND_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, THUMB_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_thumb_rom0_to_rom1_seeded_prefetch_queue_extension_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS,
        THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_SOURCE_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 4)));

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE,
    );

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_POST_SECOND_FALLTHROUGH_PREFETCH_STATE,
    );

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE,
    );

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FIFTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM0_TO_ROM1_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[5],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, THUMB_SEEDED_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_arm_rom1_to_rom2_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_FALLTHROUGH_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_SOURCE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_ROM1_TO_ROM2_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_arm_rom1_to_rom2_seeded_prefetch_queue_extension_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_SOURCE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 8)));

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE,
    );

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SECOND_FALLTHROUGH_PREFETCH_STATE,
    );

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE,
    );

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_thumb_rom1_to_rom2_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM1_TO_ROM2_FALLTHROUGH_BASELINE_CYCLE_COUNTS,
        THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_SOURCE_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_ROM1_TO_ROM2_FALLTHROUGH_POST_SECOND_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, THUMB_ROM1_TO_ROM2_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_thumb_rom1_to_rom2_seeded_prefetch_queue_extension_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_SOURCE_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 8)));

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE,
    );

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_SECOND_FALLTHROUGH_PREFETCH_STATE,
    );

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_THIRD_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE,
    );

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FOURTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE,
    );

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_ROM0_TO_ROM1_FIFTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[5],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(
        &prefetched_machine,
        THUMB_ROM1_TO_ROM2_SEEDED_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE,
    );
}
