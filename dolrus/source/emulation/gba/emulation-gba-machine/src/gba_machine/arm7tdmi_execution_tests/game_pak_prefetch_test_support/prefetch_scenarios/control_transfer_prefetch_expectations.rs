use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::execution_test_support::{
    ArmGamePakPrefetchControlTransferScenario, GamePakPrefetchTargetOpcode, ThumbGamePakPrefetchControlTransferScenario,
};
use super::control_transfer_scenario_catalog::*;
use super::prefetch_expectation_types::{
    BlockTransferProgramCounterControlTransferPrefetchExpectation, RegisterExpectation, RomBoundarySingleControlTransferPrefetchExpectation,
    SingleControlTransferPrefetchExpectation, StatusRestoringProgramCounterControlTransferPrefetchExpectation,
    ThumbBranchWithLinkControlTransferPrefetchExpectation,
};

pub(in super::super::super) fn arm_branch_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    arm_single_control_transfer_prefetch_expectation(
        ARM_BRANCH_PREFETCH_SCENARIO,
        19,
        14,
        None,
        None,
        RegisterExpectation { register_index: 4, value: 4 },
    )
}

pub(in super::super::super) fn arm_branch_with_link_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    arm_single_control_transfer_prefetch_expectation(
        ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
        19,
        14,
        None,
        Some(RegisterExpectation {
            register_index: ARM_LINK_REGISTER_INDEX,
            value: ARM_BRANCH_WITH_LINK_LINK_REGISTER_VALUE,
        }),
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super::super) fn arm_register_move_program_counter_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    arm_single_control_transfer_prefetch_expectation(
        ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        19,
        14,
        None,
        None,
        RegisterExpectation { register_index: 6, value: 6 },
    )
}

pub(in super::super::super) fn arm_branch_exchange_program_counter_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    arm_single_control_transfer_prefetch_expectation(
        ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
        13,
        8,
        Some(ArmExecutionMode::Thumb),
        None,
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super::super) fn thumb_branch_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    thumb_single_control_transfer_prefetch_expectation(
        THUMB_BRANCH_PREFETCH_SCENARIO,
        10,
        8,
        None,
        None,
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super::super) fn thumb_high_register_move_program_counter_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    thumb_single_control_transfer_prefetch_expectation(
        THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        10,
        8,
        None,
        None,
        RegisterExpectation { register_index: 6, value: 6 },
    )
}

pub(in super::super::super) fn thumb_branch_exchange_program_counter_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    thumb_single_control_transfer_prefetch_expectation(
        THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
        16,
        14,
        Some(ArmExecutionMode::Arm),
        None,
        RegisterExpectation { register_index: 4, value: 4 },
    )
}

pub(in super::super::super) fn arm_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        0x0800_0000,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Arm,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        ARM_GAME_PAK_TARGET_CYCLE_COUNT,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        0x0800_0000,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Arm,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        ARM_GAME_PAK_TARGET_CYCLE_COUNT,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_empty_special_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        0x0800_0000,
        ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_TARGET_CYCLE_COUNT,
        ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom0_to_rom1_branch_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    arm_rom_boundary_single_control_transfer_prefetch_expectation(
        ARM_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO,
        ARM_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 4, value: 4 },
    )
}

pub(in super::super::super) fn arm_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    arm_rom_boundary_single_control_transfer_prefetch_expectation(
        ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
        ARM_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        Some(RegisterExpectation {
            register_index: ARM_LINK_REGISTER_INDEX,
            value: ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_LINK_REGISTER_VALUE,
        }),
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super::super) fn arm_rom0_to_rom1_register_move_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    arm_rom_boundary_single_control_transfer_prefetch_expectation(
        ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        ARM_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 6, value: 6 },
    )
}

pub(in super::super::super) fn arm_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    arm_rom_boundary_single_control_transfer_prefetch_expectation(
        ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
        ARM_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        Some(ArmExecutionMode::Thumb),
        None,
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super::super) fn thumb_rom0_to_rom1_branch_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    thumb_rom_boundary_single_control_transfer_prefetch_expectation(
        THUMB_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO,
        THUMB_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super::super) fn thumb_rom0_to_rom1_high_register_move_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    thumb_rom_boundary_single_control_transfer_prefetch_expectation(
        THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        THUMB_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 6, value: 6 },
    )
}

pub(in super::super::super) fn thumb_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    thumb_rom_boundary_single_control_transfer_prefetch_expectation(
        THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
        THUMB_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        Some(ArmExecutionMode::Arm),
        None,
        RegisterExpectation { register_index: 4, value: 4 },
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_branch_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    arm_rom_boundary_single_control_transfer_prefetch_expectation(
        ARM_ROM1_TO_ROM2_BRANCH_PREFETCH_SCENARIO,
        ARM_ROM1_TO_ROM2_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 4, value: 4 },
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_branch_with_link_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    arm_rom_boundary_single_control_transfer_prefetch_expectation(
        ARM_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
        ARM_ROM1_TO_ROM2_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        Some(RegisterExpectation {
            register_index: ARM_LINK_REGISTER_INDEX,
            value: ARM_ROM1_TO_ROM2_BRANCH_WITH_LINK_LINK_REGISTER_VALUE,
        }),
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_register_move_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    arm_rom_boundary_single_control_transfer_prefetch_expectation(
        ARM_ROM1_TO_ROM2_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        ARM_ROM1_TO_ROM2_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 6, value: 6 },
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    arm_rom_boundary_single_control_transfer_prefetch_expectation(
        ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
        ARM_ROM1_TO_ROM2_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        Some(ArmExecutionMode::Thumb),
        None,
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super::super) fn thumb_rom1_to_rom2_branch_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    thumb_rom_boundary_single_control_transfer_prefetch_expectation(
        THUMB_ROM1_TO_ROM2_BRANCH_PREFETCH_SCENARIO,
        THUMB_ROM1_TO_ROM2_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super::super) fn thumb_rom1_to_rom2_high_register_move_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    thumb_rom_boundary_single_control_transfer_prefetch_expectation(
        THUMB_ROM1_TO_ROM2_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        THUMB_ROM1_TO_ROM2_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 6, value: 6 },
    )
}

pub(in super::super::super) fn thumb_rom1_to_rom2_branch_exchange_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    thumb_rom_boundary_single_control_transfer_prefetch_expectation(
        THUMB_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
        THUMB_ROM1_TO_ROM2_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        ARM_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        Some(ArmExecutionMode::Arm),
        None,
        RegisterExpectation { register_index: 4, value: 4 },
    )
}

pub(in super::super::super) fn arm_special_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        0x0800_0000,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_TARGET_CYCLE_COUNT,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom0_to_rom1_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Arm,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Arm,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom0_to_rom1_empty_special_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom0_to_rom1_special_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Arm,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        ARM_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Arm,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        ARM_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_empty_special_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_special_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn thumb_pop_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Thumb,
        0x0800_0000,
        THUMB_POP_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        THUMB_POP_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_TARGET_CYCLE_COUNT,
        THUMB_POP_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn thumb_rom0_to_rom1_pop_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        THUMB_POP_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        THUMB_POP_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn thumb_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Thumb,
        0x0800_0000,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_TARGET_CYCLE_COUNT,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn thumb_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn thumb_rom1_to_rom2_pop_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        THUMB_POP_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        THUMB_POP_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn thumb_rom1_to_rom2_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    status_restoring_program_counter_control_transfer_prefetch_expectation(
        ARM_STATUS_RESTORING_REGISTER_MOVE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_TARGET_CYCLE_COUNT,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom0_to_rom1_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    status_restoring_program_counter_control_transfer_prefetch_expectation(
        ARM_STATUS_RESTORING_REGISTER_MOVE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom0_to_rom1_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    status_restoring_program_counter_control_transfer_prefetch_expectation(
        ARM_STATUS_RESTORING_IMMEDIATE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        0x0000_0000,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        1,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    status_restoring_program_counter_control_transfer_prefetch_expectation(
        ARM_STATUS_RESTORING_REGISTER_MOVE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    status_restoring_program_counter_control_transfer_prefetch_expectation(
        ARM_STATUS_RESTORING_IMMEDIATE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        0x0000_0000,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        1,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn arm_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    status_restoring_program_counter_control_transfer_prefetch_expectation(
        ARM_STATUS_RESTORING_IMMEDIATE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        0x0000_0000,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        1,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super::super) fn thumb_branch_with_link_control_transfer_prefetch_expectation(
    baseline_branch_prefix_cycles: u32,
    prefetched_branch_prefix_cycles: u32,
    baseline_branch_suffix_cycles: u32,
    prefetched_branch_suffix_cycles: u32,
) -> ThumbBranchWithLinkControlTransferPrefetchExpectation {
    ThumbBranchWithLinkControlTransferPrefetchExpectation {
        branch_prefix_opcode_bits: THUMB_BRANCH_WITH_LINK_BRANCH_PREFIX_OPCODE_BITS,
        baseline_branch_prefix_cycles,
        prefetched_branch_prefix_cycles,
        branch_prefix_link_register_value: THUMB_BRANCH_WITH_LINK_BRANCH_PREFIX_LINK_REGISTER_VALUE,
        branch_suffix_opcode_bits: THUMB_BRANCH_WITH_LINK_BRANCH_SUFFIX_OPCODE_BITS,
        baseline_branch_suffix_cycles,
        prefetched_branch_suffix_cycles,
        branch_suffix_link_register_value: THUMB_BRANCH_WITH_LINK_BRANCH_SUFFIX_LINK_REGISTER_VALUE,
        target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits: THUMB_BRANCH_WITH_LINK_TARGET_OPCODE_BITS,
        target_cycle_count: THUMB_GAME_PAK_TARGET_CYCLE_COUNT,
        target_register_expectation: THUMB_BRANCH_WITH_LINK_TARGET_REGISTER_EXPECTATION,
    }
}

pub(in super::super::super) fn thumb_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation(
    baseline_branch_prefix_cycles: u32,
    prefetched_branch_prefix_cycles: u32,
    baseline_branch_suffix_cycles: u32,
    prefetched_branch_suffix_cycles: u32,
) -> ThumbBranchWithLinkControlTransferPrefetchExpectation {
    ThumbBranchWithLinkControlTransferPrefetchExpectation {
        branch_prefix_opcode_bits: THUMB_BRANCH_WITH_LINK_BRANCH_PREFIX_OPCODE_BITS,
        baseline_branch_prefix_cycles,
        prefetched_branch_prefix_cycles,
        branch_prefix_link_register_value: THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_PREFIX_LINK_REGISTER_VALUE,
        branch_suffix_opcode_bits: THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_SUFFIX_OPCODE_BITS,
        baseline_branch_suffix_cycles,
        prefetched_branch_suffix_cycles,
        branch_suffix_link_register_value: THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_SUFFIX_LINK_REGISTER_VALUE,
        target_instruction_address: GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits: THUMB_BRANCH_WITH_LINK_TARGET_OPCODE_BITS,
        target_cycle_count: THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        target_register_expectation: THUMB_BRANCH_WITH_LINK_TARGET_REGISTER_EXPECTATION,
    }
}

pub(in super::super::super) fn thumb_rom1_to_rom2_branch_with_link_control_transfer_prefetch_expectation(
    baseline_branch_prefix_cycles: u32,
    prefetched_branch_prefix_cycles: u32,
    baseline_branch_suffix_cycles: u32,
    prefetched_branch_suffix_cycles: u32,
) -> ThumbBranchWithLinkControlTransferPrefetchExpectation {
    ThumbBranchWithLinkControlTransferPrefetchExpectation {
        branch_prefix_opcode_bits: THUMB_BRANCH_WITH_LINK_BRANCH_PREFIX_OPCODE_BITS,
        baseline_branch_prefix_cycles,
        prefetched_branch_prefix_cycles,
        branch_prefix_link_register_value: THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_BRANCH_PREFIX_LINK_REGISTER_VALUE,
        branch_suffix_opcode_bits: THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_SUFFIX_OPCODE_BITS,
        baseline_branch_suffix_cycles,
        prefetched_branch_suffix_cycles,
        branch_suffix_link_register_value: THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_BRANCH_SUFFIX_LINK_REGISTER_VALUE,
        target_instruction_address: GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits: THUMB_BRANCH_WITH_LINK_TARGET_OPCODE_BITS,
        target_cycle_count: THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT,
        target_register_expectation: THUMB_BRANCH_WITH_LINK_TARGET_REGISTER_EXPECTATION,
    }
}

fn arm_single_control_transfer_prefetch_expectation(
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_register_expectation: RegisterExpectation,
) -> SingleControlTransferPrefetchExpectation {
    let (target_execution_mode, target_opcode_bits, target_cycle_count) = single_control_transfer_target_expectation(scenario.target_opcode);

    SingleControlTransferPrefetchExpectation {
        source_execution_mode: ArmExecutionMode::Arm,
        source_opcode_bits: ARM_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS,
        source_register_expectation: SINGLE_CONTROL_TRANSFER_SOURCE_REGISTER_EXPECTATION,
        control_transfer_execution_mode: ArmExecutionMode::Arm,
        control_transfer_instruction_address: ARM_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        control_transfer_opcode_bits: scenario.control_transfer_opcode,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectation,
        target_execution_mode,
        target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

fn thumb_single_control_transfer_prefetch_expectation(
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_register_expectation: RegisterExpectation,
) -> SingleControlTransferPrefetchExpectation {
    assert_eq!(scenario.control_transfer_opcodes.len(), 1);

    let (target_execution_mode, target_opcode_bits, target_cycle_count) = single_control_transfer_target_expectation(scenario.target_opcode);

    SingleControlTransferPrefetchExpectation {
        source_execution_mode: ArmExecutionMode::Thumb,
        source_opcode_bits: THUMB_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS,
        source_register_expectation: SINGLE_CONTROL_TRANSFER_SOURCE_REGISTER_EXPECTATION,
        control_transfer_execution_mode: ArmExecutionMode::Thumb,
        control_transfer_instruction_address: THUMB_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        control_transfer_opcode_bits: u32::from(scenario.control_transfer_opcodes[0]),
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectation,
        target_execution_mode,
        target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

fn single_control_transfer_target_expectation(target_opcode: GamePakPrefetchTargetOpcode) -> (ArmExecutionMode, u32, u32) {
    match target_opcode {
        GamePakPrefetchTargetOpcode::Arm(opcode_bits) => (ArmExecutionMode::Arm, opcode_bits, ARM_GAME_PAK_TARGET_CYCLE_COUNT),
        GamePakPrefetchTargetOpcode::Thumb(opcode_bits) => (ArmExecutionMode::Thumb, u32::from(opcode_bits), THUMB_GAME_PAK_TARGET_CYCLE_COUNT),
    }
}

fn rom_boundary_single_control_transfer_target_expectation(
    target_opcode: GamePakPrefetchTargetOpcode,
    arm_target_cycle_count: u32,
    thumb_target_cycle_count: u32,
) -> (ArmExecutionMode, u32, u32) {
    match target_opcode {
        GamePakPrefetchTargetOpcode::Arm(opcode_bits) => (ArmExecutionMode::Arm, opcode_bits, arm_target_cycle_count),
        GamePakPrefetchTargetOpcode::Thumb(opcode_bits) => (ArmExecutionMode::Thumb, u32::from(opcode_bits), thumb_target_cycle_count),
    }
}

fn block_transfer_program_counter_control_transfer_prefetch_expectation(
    instruction_execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: ArmExecutionMode,
    post_control_transfer_register_expectations: &'static [(usize, u32)],
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_expectation: RegisterExpectation,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    BlockTransferProgramCounterControlTransferPrefetchExpectation {
        instruction_execution_mode,
        instruction_address,
        opcode_bits,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectations,
        target_instruction_address,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

fn arm_rom_boundary_single_control_transfer_prefetch_expectation(
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
    control_transfer_instruction_address: u32,
    target_instruction_address: u32,
    arm_target_cycle_count: u32,
    thumb_target_cycle_count: u32,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_register_expectation: RegisterExpectation,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    let (target_execution_mode, target_opcode_bits, target_cycle_count) =
        rom_boundary_single_control_transfer_target_expectation(scenario.target_opcode, arm_target_cycle_count, thumb_target_cycle_count);

    RomBoundarySingleControlTransferPrefetchExpectation {
        control_transfer_execution_mode: ArmExecutionMode::Arm,
        control_transfer_instruction_address,
        control_transfer_opcode_bits: scenario.control_transfer_opcode,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectation,
        target_execution_mode,
        target_instruction_address,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

fn thumb_rom_boundary_single_control_transfer_prefetch_expectation(
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
    control_transfer_instruction_address: u32,
    target_instruction_address: u32,
    arm_target_cycle_count: u32,
    thumb_target_cycle_count: u32,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_register_expectation: RegisterExpectation,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    assert_eq!(scenario.control_transfer_opcodes.len(), 1);

    let (target_execution_mode, target_opcode_bits, target_cycle_count) =
        rom_boundary_single_control_transfer_target_expectation(scenario.target_opcode, arm_target_cycle_count, thumb_target_cycle_count);

    RomBoundarySingleControlTransferPrefetchExpectation {
        control_transfer_execution_mode: ArmExecutionMode::Thumb,
        control_transfer_instruction_address,
        control_transfer_opcode_bits: u32::from(scenario.control_transfer_opcodes[0]),
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectation,
        target_execution_mode,
        target_instruction_address,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

fn status_restoring_program_counter_control_transfer_prefetch_expectation(
    control_transfer_opcode_bits: u32,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_expectation: RegisterExpectation,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    StatusRestoringProgramCounterControlTransferPrefetchExpectation {
        control_transfer_opcode_bits,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        target_instruction_address,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}
