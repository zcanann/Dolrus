use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::super::execution_test_support::{
    build_arm_game_pak_load_multiple_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_load_multiple_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom0_to_rom1_special_load_multiple_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_load_multiple_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_rom1_to_rom2_special_load_multiple_branch_exchange_prefetch_test_machine,
    build_arm_game_pak_special_load_multiple_branch_exchange_prefetch_test_machine, build_thumb_game_pak_load_multiple_branch_exchange_prefetch_test_machine,
    build_thumb_game_pak_rom0_to_rom1_load_multiple_branch_exchange_prefetch_test_machine,
    build_thumb_game_pak_rom1_to_rom2_load_multiple_branch_exchange_prefetch_test_machine,
};
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_register_expectations, expected_post_refill_program_counter,
};
use super::super::prefetch_scenarios::{
    RegisterExpectation, arm_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    arm_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    arm_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    thumb_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    thumb_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation,
    thumb_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation,
};
use super::shared_control_transfer_assertion_support::{
    GAME_PAK_BASELINE_WAITCNT, GAME_PAK_PREFETCHED_WAITCNT, ROM0_TO_ROM1_BASELINE_WAITCNT, ROM0_TO_ROM1_PREFETCHED_WAITCNT, ROM1_TO_ROM2_BASELINE_WAITCNT,
    ROM1_TO_ROM2_PREFETCHED_WAITCNT, assert_execution_mode, assert_program_counter, assert_target_step,
};

const ARM_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0xE8B0_00FE;
const ARM_SPECIAL_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0xE8F0_00FE;
const ARM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT: u32 = 15;
const ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT: u32 = 16;
const ARM_ROM0_TO_ROM1_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT: u32 = 14;
const ARM_ROM0_TO_ROM1_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT: u32 = 18;
const ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT: u32 = 18;
const ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT: u32 = 20;
const THUMB_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0x0000_C8FE;
const THUMB_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT: u32 = 12;
const THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT: u32 = 13;
const THUMB_ROM0_TO_ROM1_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT: u32 = 12;
const THUMB_ROM0_TO_ROM1_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT: u32 = 14;
const THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT: u32 = 13;
const THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT: u32 = 13;
const ARM_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const THUMB_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
const THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFE;
const THUMB_ROM1_TO_ROM2_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFE;

const ARM_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 8] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0300_011C,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0x1111_1111,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x2222_2222,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0800_0021,
    },
    RegisterExpectation {
        register_index: 4,
        value: 0x4444_4444,
    },
    RegisterExpectation {
        register_index: 5,
        value: 0x5555_5555,
    },
    RegisterExpectation {
        register_index: 6,
        value: 0x6666_6666,
    },
    RegisterExpectation {
        register_index: 7,
        value: 0x7777_7777,
    },
];
const ARM_ROM0_TO_ROM1_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 8] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0300_011C,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0x1111_1111,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x2222_2222,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0A00_0021,
    },
    RegisterExpectation {
        register_index: 4,
        value: 0x4444_4444,
    },
    RegisterExpectation {
        register_index: 5,
        value: 0x5555_5555,
    },
    RegisterExpectation {
        register_index: 6,
        value: 0x6666_6666,
    },
    RegisterExpectation {
        register_index: 7,
        value: 0x7777_7777,
    },
];
const ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 8] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0300_011C,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0x1111_1111,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x2222_2222,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0C00_0021,
    },
    RegisterExpectation {
        register_index: 4,
        value: 0x4444_4444,
    },
    RegisterExpectation {
        register_index: 5,
        value: 0x5555_5555,
    },
    RegisterExpectation {
        register_index: 6,
        value: 0x6666_6666,
    },
    RegisterExpectation {
        register_index: 7,
        value: 0x7777_7777,
    },
];
const THUMB_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 8] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0300_011C,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0x1111_1111,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x2222_2222,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0800_0020,
    },
    RegisterExpectation {
        register_index: 4,
        value: 0x4444_4444,
    },
    RegisterExpectation {
        register_index: 5,
        value: 0x5555_5555,
    },
    RegisterExpectation {
        register_index: 6,
        value: 0x6666_6666,
    },
    RegisterExpectation {
        register_index: 7,
        value: 0x7777_7777,
    },
];
const THUMB_ROM0_TO_ROM1_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 8] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0300_011C,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0x1111_1111,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x2222_2222,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0A00_0020,
    },
    RegisterExpectation {
        register_index: 4,
        value: 0x4444_4444,
    },
    RegisterExpectation {
        register_index: 5,
        value: 0x5555_5555,
    },
    RegisterExpectation {
        register_index: 6,
        value: 0x6666_6666,
    },
    RegisterExpectation {
        register_index: 7,
        value: 0x7777_7777,
    },
];
const THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 8] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0300_011C,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0x1111_1111,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x2222_2222,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0C00_0020,
    },
    RegisterExpectation {
        register_index: 4,
        value: 0x4444_4444,
    },
    RegisterExpectation {
        register_index: 5,
        value: 0x5555_5555,
    },
    RegisterExpectation {
        register_index: 6,
        value: 0x6666_6666,
    },
    RegisterExpectation {
        register_index: 7,
        value: 0x7777_7777,
    },
];

pub(in super::super::super) fn assert_arm_load_multiple_branch_exchange_to_thumb_prefetch_behavior() {
    let control_transfer_expectation = arm_branch_exchange_program_counter_control_transfer_prefetch_expectation();

    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_load_multiple_branch_exchange_prefetch_test_machine(GAME_PAK_BASELINE_WAITCNT),
        0x0800_0000,
        ARM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT,
        &ARM_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        None,
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.baseline_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_load_multiple_branch_exchange_prefetch_test_machine(GAME_PAK_PREFETCHED_WAITCNT),
        0x0800_0000,
        ARM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT,
        &ARM_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 4)),
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.prefetched_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
}

pub(in super::super::super) fn assert_arm_special_load_multiple_branch_exchange_to_thumb_prefetch_behavior() {
    let control_transfer_expectation = arm_branch_exchange_program_counter_control_transfer_prefetch_expectation();

    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_special_load_multiple_branch_exchange_prefetch_test_machine(GAME_PAK_BASELINE_WAITCNT),
        0x0800_0000,
        ARM_SPECIAL_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT,
        &ARM_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        None,
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.baseline_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_special_load_multiple_branch_exchange_prefetch_test_machine(GAME_PAK_PREFETCHED_WAITCNT),
        0x0800_0000,
        ARM_SPECIAL_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT,
        &ARM_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 4)),
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.prefetched_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_load_multiple_branch_exchange_to_thumb_prefetch_behavior() {
    let control_transfer_expectation = arm_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation(14, 11);

    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_rom0_to_rom1_load_multiple_branch_exchange_prefetch_test_machine(ROM0_TO_ROM1_BASELINE_WAITCNT),
        0x09FF_FFF8,
        ARM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT,
        &ARM_ROM0_TO_ROM1_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        None,
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.baseline_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_rom0_to_rom1_load_multiple_branch_exchange_prefetch_test_machine(ROM0_TO_ROM1_PREFETCHED_WAITCNT),
        0x09FF_FFF8,
        ARM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT,
        &ARM_ROM0_TO_ROM1_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 4)),
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.prefetched_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_special_load_multiple_branch_exchange_to_thumb_prefetch_behavior() {
    let control_transfer_expectation = arm_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation(14, 11);

    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_rom0_to_rom1_special_load_multiple_branch_exchange_prefetch_test_machine(ROM0_TO_ROM1_BASELINE_WAITCNT),
        0x09FF_FFF8,
        ARM_SPECIAL_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT,
        &ARM_ROM0_TO_ROM1_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        None,
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.baseline_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_rom0_to_rom1_special_load_multiple_branch_exchange_prefetch_test_machine(ROM0_TO_ROM1_PREFETCHED_WAITCNT),
        0x09FF_FFF8,
        ARM_SPECIAL_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_ROM0_TO_ROM1_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT,
        &ARM_ROM0_TO_ROM1_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 4)),
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.prefetched_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_load_multiple_branch_exchange_to_thumb_prefetch_behavior() {
    let control_transfer_expectation = arm_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation(17, 8);

    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_rom1_to_rom2_load_multiple_branch_exchange_prefetch_test_machine(ROM1_TO_ROM2_BASELINE_WAITCNT),
        0x0BFF_FFF8,
        ARM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT,
        &ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        None,
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.baseline_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_rom1_to_rom2_load_multiple_branch_exchange_prefetch_test_machine(ROM1_TO_ROM2_PREFETCHED_WAITCNT),
        0x0BFF_FFF8,
        ARM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT,
        &ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2)),
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.prefetched_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_special_load_multiple_branch_exchange_to_thumb_prefetch_behavior() {
    let control_transfer_expectation = arm_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation(17, 8);

    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_rom1_to_rom2_special_load_multiple_branch_exchange_prefetch_test_machine(ROM1_TO_ROM2_BASELINE_WAITCNT),
        0x0BFF_FFF8,
        ARM_SPECIAL_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT,
        &ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        None,
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.baseline_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
    assert_arm_block_transfer_branch_exchange_machine_behavior(
        build_arm_game_pak_rom1_to_rom2_special_load_multiple_branch_exchange_prefetch_test_machine(ROM1_TO_ROM2_PREFETCHED_WAITCNT),
        0x0BFF_FFF8,
        ARM_SPECIAL_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT,
        &ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2)),
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.prefetched_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("ARM branch exchange should switch to Thumb mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
}

pub(in super::super::super) fn assert_thumb_load_multiple_branch_exchange_to_arm_prefetch_behavior() {
    let control_transfer_expectation = thumb_branch_exchange_program_counter_control_transfer_prefetch_expectation();

    assert_thumb_load_multiple_branch_exchange_machine_behavior(
        build_thumb_game_pak_load_multiple_branch_exchange_prefetch_test_machine(GAME_PAK_BASELINE_WAITCNT),
        0x0800_0000,
        THUMB_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT,
        &THUMB_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        THUMB_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        None,
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.baseline_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("Thumb branch exchange should switch to ARM mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
    assert_thumb_load_multiple_branch_exchange_machine_behavior(
        build_thumb_game_pak_load_multiple_branch_exchange_prefetch_test_machine(GAME_PAK_PREFETCHED_WAITCNT),
        0x0800_0000,
        THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT,
        &THUMB_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        THUMB_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 4)),
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.prefetched_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("Thumb branch exchange should switch to ARM mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
}

pub(in super::super::super) fn assert_thumb_rom0_to_rom1_load_multiple_branch_exchange_to_arm_prefetch_behavior() {
    let control_transfer_expectation = thumb_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation(22, 21);

    assert_thumb_load_multiple_branch_exchange_machine_behavior(
        build_thumb_game_pak_rom0_to_rom1_load_multiple_branch_exchange_prefetch_test_machine(ROM0_TO_ROM1_BASELINE_WAITCNT),
        0x09FF_FFFC,
        THUMB_ROM0_TO_ROM1_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT,
        &THUMB_ROM0_TO_ROM1_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        None,
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.baseline_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("Thumb branch exchange should switch to ARM mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
    assert_thumb_load_multiple_branch_exchange_machine_behavior(
        build_thumb_game_pak_rom0_to_rom1_load_multiple_branch_exchange_prefetch_test_machine(ROM0_TO_ROM1_PREFETCHED_WAITCNT),
        0x09FF_FFFC,
        THUMB_ROM0_TO_ROM1_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT,
        &THUMB_ROM0_TO_ROM1_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 3)),
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.prefetched_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("Thumb branch exchange should switch to ARM mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
}

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_load_multiple_branch_exchange_to_arm_prefetch_behavior() {
    let control_transfer_expectation = thumb_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation(16, 12);

    assert_thumb_load_multiple_branch_exchange_machine_behavior(
        build_thumb_game_pak_rom1_to_rom2_load_multiple_branch_exchange_prefetch_test_machine(ROM1_TO_ROM2_BASELINE_WAITCNT),
        0x0BFF_FFFC,
        THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNT,
        &THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        THUMB_ROM1_TO_ROM2_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        None,
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.baseline_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("Thumb branch exchange should switch to ARM mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
    assert_thumb_load_multiple_branch_exchange_machine_behavior(
        build_thumb_game_pak_rom1_to_rom2_load_multiple_branch_exchange_prefetch_test_machine(ROM1_TO_ROM2_PREFETCHED_WAITCNT),
        0x0BFF_FFFC,
        THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNT,
        &THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_BRANCH_EXCHANGE_SOURCE_REGISTER_EXPECTATIONS,
        THUMB_ROM1_TO_ROM2_BRANCH_EXCHANGE_INSTRUCTION_ADDRESS,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 4)),
        control_transfer_expectation.control_transfer_opcode_bits,
        control_transfer_expectation.prefetched_control_transfer_cycles,
        control_transfer_expectation
            .post_control_transfer_execution_mode
            .expect("Thumb branch exchange should switch to ARM mode"),
        control_transfer_expectation.target_execution_mode,
        control_transfer_expectation.target_instruction_address,
        control_transfer_expectation.target_opcode_bits,
        control_transfer_expectation.target_cycle_count,
        control_transfer_expectation.target_register_expectation,
    );
}

fn assert_arm_block_transfer_branch_exchange_machine_behavior(
    mut machine: GbaMachine,
    block_transfer_instruction_address: u32,
    block_transfer_opcode_bits: u32,
    block_transfer_cycle_count: u32,
    source_register_expectations: &[RegisterExpectation],
    branch_exchange_instruction_address: u32,
    post_block_transfer_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    control_transfer_opcode_bits: u32,
    control_transfer_cycle_count: u32,
    post_control_transfer_execution_mode: ArmExecutionMode,
    target_execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_expectation: RegisterExpectation,
) {
    assert_next_instruction_step(
        &mut machine,
        ArmExecutionMode::Arm,
        block_transfer_instruction_address,
        block_transfer_opcode_bits,
        block_transfer_cycle_count,
    );
    assert_register_expectations(&machine, source_register_expectations);
    assert_game_pak_prefetch_state(&machine, post_block_transfer_prefetch_state);

    let expected_post_control_transfer_program_counter = expected_post_refill_program_counter(target_execution_mode, target_instruction_address);
    assert_next_instruction_step(
        &mut machine,
        ArmExecutionMode::Arm,
        branch_exchange_instruction_address,
        control_transfer_opcode_bits,
        control_transfer_cycle_count,
    );
    assert_execution_mode(&machine, post_control_transfer_execution_mode);
    assert_program_counter(&machine, expected_post_control_transfer_program_counter);
    assert_game_pak_prefetch_state(&machine, None);
    assert_target_step(
        &mut machine,
        target_execution_mode,
        target_instruction_address,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    );
}

fn assert_thumb_load_multiple_branch_exchange_machine_behavior(
    mut machine: GbaMachine,
    block_transfer_instruction_address: u32,
    block_transfer_cycle_count: u32,
    source_register_expectations: &[RegisterExpectation],
    branch_exchange_instruction_address: u32,
    post_block_transfer_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    control_transfer_opcode_bits: u32,
    control_transfer_cycle_count: u32,
    post_control_transfer_execution_mode: ArmExecutionMode,
    target_execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_expectation: RegisterExpectation,
) {
    assert_next_instruction_step(
        &mut machine,
        ArmExecutionMode::Thumb,
        block_transfer_instruction_address,
        THUMB_LOAD_MULTIPLE_OPCODE_BITS,
        block_transfer_cycle_count,
    );
    assert_register_expectations(&machine, source_register_expectations);
    assert_game_pak_prefetch_state(&machine, post_block_transfer_prefetch_state);

    let expected_post_control_transfer_program_counter = expected_post_refill_program_counter(target_execution_mode, target_instruction_address);
    assert_next_instruction_step(
        &mut machine,
        ArmExecutionMode::Thumb,
        branch_exchange_instruction_address,
        control_transfer_opcode_bits,
        control_transfer_cycle_count,
    );
    assert_execution_mode(&machine, post_control_transfer_execution_mode);
    assert_program_counter(&machine, expected_post_control_transfer_program_counter);
    assert_game_pak_prefetch_state(&machine, None);
    assert_target_step(
        &mut machine,
        target_execution_mode,
        target_instruction_address,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    );
}
