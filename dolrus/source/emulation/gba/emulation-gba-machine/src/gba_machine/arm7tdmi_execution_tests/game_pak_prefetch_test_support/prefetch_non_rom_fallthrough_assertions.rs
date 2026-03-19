use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation,
};
use super::prefetch_scenarios::RegisterExpectation;

const BASELINE_WAITCNT: u16 = 0x0414;
const PREFETCHED_WAITCNT: u16 = 0x4414;

const ARM_NON_ROM_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 3] = [13, 4, 4];
const ARM_NON_ROM_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [11, 1, 1];
const ARM_NON_ROM_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS: [u32; 6] = [13, 4, 11, 4, 4, 4];
const ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [11, 1, 8, 1, 1, 1];
const ARM_NON_ROM_STORE_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 3] = [7, 4, 4];
const ARM_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [6, 2, 4];
const THUMB_NON_ROM_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 4] = [11, 2, 2, 2];
const THUMB_NON_ROM_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 4] = [9, 1, 1, 1];
const THUMB_NON_ROM_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS: [u32; 8] = [11, 2, 9, 2, 2, 2, 2, 2];
const THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS: [u32; 8] = [9, 1, 8, 1, 1, 1, 1, 1];
const THUMB_NON_ROM_STORE_FALLTHROUGH_BASELINE_CYCLE_COUNTS: [u32; 4] = [5, 2, 2, 2];
const THUMB_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS: [u32; 4] = [4, 1, 2, 2];
const THUMB_STALE_PREFETCH_STATE_BASELINE_CYCLE_COUNTS: [u32; 4] = [9, 2, 2, 2];
const THUMB_STALE_PREFETCH_STATE_PREFETCHED_CYCLE_COUNTS: [u32; 4] = [9, 1, 1, 1];
const THUMB_PREFETCH_CAPACITY_BASELINE_CYCLE_COUNTS: [u32; 10] = [9, 2, 2, 2, 2, 2, 2, 2, 2, 2];
const THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS: [u32; 10] = [8, 1, 1, 1, 1, 1, 1, 1, 1, 2];

const ARM_NON_ROM_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 6));
const ARM_NON_ROM_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 4));
const ARM_NON_ROM_FALLTHROUGH_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 2));
const ARM_NON_ROM_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 6));
const ARM_NON_ROM_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 4));
const ARM_NON_ROM_QUEUE_EXTENSION_POST_SECOND_LOAD_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 8));
const ARM_NON_ROM_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0010, 6));
const ARM_NON_ROM_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0014, 4));
const ARM_NON_ROM_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0018, 2));
const ARM_NON_ROM_STORE_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 1));
const THUMB_NON_ROM_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 6));
const THUMB_NON_ROM_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 5));
const THUMB_NON_ROM_FALLTHROUGH_POST_SECOND_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0006, 4));
const THUMB_NON_ROM_FALLTHROUGH_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 3));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 6));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 5));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_SECOND_LOAD_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0006, 8));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 7));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000A, 6));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000C, 5));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_SIXTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_000E, 4));
const THUMB_NON_ROM_QUEUE_EXTENSION_POST_SEVENTH_FALLTHROUGH_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0010, 3));
const THUMB_NON_ROM_STORE_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE: Option<GbaMachineArm7tdmiGamePakPrefetchState> =
    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 1));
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

const ARM_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const ARM_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0008;
const ARM_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_000C;
const ARM_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0010;
const ARM_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0014;
const THUMB_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const THUMB_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
const THUMB_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const THUMB_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0006;
const THUMB_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0008;
const THUMB_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_000A;
const THUMB_SIXTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_000C;
const THUMB_SEVENTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_000E;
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

const ARM_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
const ARM_STORE_SOURCE_OPCODE_BITS: u32 = 0xE580_1000;
const ARM_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_2002;
const ARM_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_3003;
const ARM_QUEUE_EXTENSION_LOAD_OPCODE_BITS: u32 = 0xE590_3000;
const ARM_THIRD_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_4004;
const ARM_FOURTH_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_5005;
const ARM_FIFTH_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_6006;
const THUMB_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
const THUMB_STORE_SOURCE_OPCODE_BITS: u32 = 0x0000_8001;
const THUMB_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2202;
const THUMB_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2303;
const THUMB_QUEUE_EXTENSION_LOAD_OPCODE_BITS: u32 = 0x0000_6803;
const THUMB_THIRD_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2404;
const THUMB_FOURTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2505;
const THUMB_FIFTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2606;
const THUMB_SIXTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2707;
const THUMB_SEVENTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2008;
const THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2109;
const THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_220A;

const ARM_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0x1234_5678,
};
const ARM_SECOND_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 3,
    value: 0x1234_5678,
};
const ARM_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0014,
};
const ARM_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0020,
};
const THUMB_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
const THUMB_SECOND_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 3,
    value: 0xCAFE_BABE,
};
const THUMB_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_000C,
};
const THUMB_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0014,
};
const THUMB_STALE_PREFETCH_STATE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_000E,
};
const THUMB_PREFETCH_CAPACITY_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_001A,
};
const FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
const SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
const ARM_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };
const THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
const THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };
const THUMB_SIXTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 7, value: 7 };
const THUMB_SEVENTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 0, value: 8 };
const THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 9 };
const THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 10 };

pub(in super::super) fn assert_arm_non_rom_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_NON_ROM_FALLTHROUGH_BASELINE_CYCLE_COUNTS,
        ARM_NON_ROM_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_SOURCE_INSTRUCTION_ADDRESS,
        ARM_SOURCE_OPCODE_BITS,
        ARM_NON_ROM_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_NON_ROM_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_NON_ROM_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_NON_ROM_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_SECOND_FALLTHROUGH_OPCODE_BITS,
        ARM_NON_ROM_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_NON_ROM_FALLTHROUGH_POST_SECOND_FALLTHROUGH_PREFETCH_STATE);
}

pub(in super::super) fn assert_thumb_non_rom_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_NON_ROM_FALLTHROUGH_BASELINE_CYCLE_COUNTS,
        THUMB_NON_ROM_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_SOURCE_OPCODE_BITS,
        THUMB_NON_ROM_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_FALLTHROUGH_POST_SOURCE_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_FALLTHROUGH_POST_FIRST_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_FALLTHROUGH_POST_SECOND_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, THUMB_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_FALLTHROUGH_POST_THIRD_FALLTHROUGH_PREFETCH_STATE);
}

pub(in super::super) fn assert_arm_non_rom_prefetch_queue_extension_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_NON_ROM_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS,
        ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_SOURCE_INSTRUCTION_ADDRESS,
        ARM_SOURCE_OPCODE_BITS,
        ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_NON_ROM_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_NON_ROM_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_QUEUE_EXTENSION_LOAD_OPCODE_BITS,
        ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, ARM_SECOND_LOAD_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_NON_ROM_QUEUE_EXTENSION_POST_SECOND_LOAD_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_THIRD_FALLTHROUGH_OPCODE_BITS,
        ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_NON_ROM_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_FOURTH_FALLTHROUGH_OPCODE_BITS,
        ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_NON_ROM_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_FIFTH_FALLTHROUGH_OPCODE_BITS,
        ARM_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[5],
    );
    assert_register_expectation(&prefetched_machine, ARM_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, ARM_NON_ROM_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE);
}

pub(in super::super) fn assert_thumb_non_rom_prefetch_queue_extension_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_NON_ROM_QUEUE_EXTENSION_BASELINE_CYCLE_COUNTS,
        THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_SOURCE_OPCODE_BITS,
        THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_QUEUE_EXTENSION_POST_SOURCE_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_QUEUE_EXTENSION_POST_FIRST_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_QUEUE_EXTENSION_LOAD_OPCODE_BITS,
        THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SECOND_LOAD_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_QUEUE_EXTENSION_POST_SECOND_LOAD_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_QUEUE_EXTENSION_POST_THIRD_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_FOURTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_QUEUE_EXTENSION_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_FIFTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[5],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_QUEUE_EXTENSION_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_SIXTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_SIXTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[6],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SIXTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_QUEUE_EXTENSION_POST_SIXTH_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_SEVENTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_SEVENTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_QUEUE_EXTENSION_PREFETCHED_CYCLE_COUNTS[7],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SEVENTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, THUMB_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_NON_ROM_QUEUE_EXTENSION_POST_SEVENTH_FALLTHROUGH_PREFETCH_STATE);
}

pub(in super::super) fn assert_arm_non_rom_store_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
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

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_FIRST_FALLTHROUGH_OPCODE_BITS,
        ARM_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        ARM_SECOND_FALLTHROUGH_OPCODE_BITS,
        ARM_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, ARM_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_thumb_non_rom_store_fallthrough_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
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

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
        THUMB_NON_ROM_STORE_FALLTHROUGH_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, THUMB_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}

pub(in super::super) fn assert_thumb_stale_prefetch_state_replacement_behavior(build_machine: fn(u16) -> GbaMachine) {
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

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_STALE_STATE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_STALE_PREFETCH_STATE_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_STALE_PREFETCH_STATE_POST_FIRST_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_STALE_STATE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_STALE_PREFETCH_STATE_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_STALE_PREFETCH_STATE_POST_SECOND_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_STALE_STATE_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
        THUMB_STALE_PREFETCH_STATE_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, THUMB_STALE_PREFETCH_STATE_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_STALE_PREFETCH_STATE_POST_THIRD_FALLTHROUGH_PREFETCH_STATE);
}

pub(in super::super) fn assert_thumb_prefetch_queue_capacity_behavior(build_machine: fn(u16) -> GbaMachine) {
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

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_PREFETCH_CAPACITY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_FIRST_FALLTHROUGH_OPCODE_BITS,
        THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[1],
    );
    assert_register_expectation(&prefetched_machine, FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_PREFETCH_CAPACITY_POST_FIRST_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_PREFETCH_CAPACITY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_SECOND_FALLTHROUGH_OPCODE_BITS,
        THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[2],
    );
    assert_register_expectation(&prefetched_machine, SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_PREFETCH_CAPACITY_POST_SECOND_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_PREFETCH_CAPACITY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_THIRD_FALLTHROUGH_OPCODE_BITS,
        THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[3],
    );
    assert_register_expectation(&prefetched_machine, THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_PREFETCH_CAPACITY_POST_THIRD_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_PREFETCH_CAPACITY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_FOURTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[4],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_PREFETCH_CAPACITY_POST_FOURTH_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_PREFETCH_CAPACITY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_FIFTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[5],
    );
    assert_register_expectation(&prefetched_machine, THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_PREFETCH_CAPACITY_POST_FIFTH_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_PREFETCH_CAPACITY_SIXTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_SIXTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[6],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SIXTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_PREFETCH_CAPACITY_POST_SIXTH_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_PREFETCH_CAPACITY_SEVENTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_SEVENTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[7],
    );
    assert_register_expectation(&prefetched_machine, THUMB_SEVENTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, THUMB_PREFETCH_CAPACITY_POST_SEVENTH_FALLTHROUGH_PREFETCH_STATE);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[8],
    );
    assert_register_expectation(&prefetched_machine, THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
        THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_OPCODE_BITS,
        THUMB_PREFETCH_CAPACITY_PREFETCHED_CYCLE_COUNTS[9],
    );
    assert_register_expectation(&prefetched_machine, THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_register_expectation(&prefetched_machine, THUMB_PREFETCH_CAPACITY_FINAL_PROGRAM_COUNTER_EXPECTATION);
    assert_game_pak_prefetch_state(&prefetched_machine, None);
}
