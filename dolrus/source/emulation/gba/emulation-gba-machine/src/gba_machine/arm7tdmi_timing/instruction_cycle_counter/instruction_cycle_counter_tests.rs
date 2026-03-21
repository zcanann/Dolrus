use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::{GBA_IO_REGISTER_WAITCNT_OFFSET, GbaIoRegisterBank};

use super::{
    GbaMachineArm7tdmiAccessKind, GbaMachineArm7tdmiAccessSource, GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionCycleCounter, access_cycle_count,
    desired_block_data_transfer_body_cycle_count, game_pak_prefetch_capacity_halfword_count, instruction_fetch_access_cycle_count,
    instruction_fetch_waitstate_cycle_count, prefetch_overlap_progress,
};
use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;

const EWRAM_INSTRUCTION_ADDRESS: u32 = 0x0200_0000;
const NON_ROM_BLOCK_TRANSFER_DATA_ADDRESS: u32 = 0x0300_0100;
const GAME_PAK_REGION_1_DATA_ADDRESS: u32 = 0x0A00_0100;
const GAME_PAK_REGION_2_DATA_ADDRESS: u32 = 0x0C00_0100;
const EMPTY_BLOCK_TRANSFER_EFFECTIVE_WORD_COUNT: u32 = 16;
const LOAD_MULTIPLE_TRANSFER_WORD_COUNT: u32 = 2;
const TEST_WAITCNT: u16 = 0x0414;
const PREFETCHED_TEST_WAITCNT: u16 = 0x4414;
const CONDITION_FAILED_PREFETCHED_TEST_WAITCNT: u16 = 0x4404;

#[derive(Clone, Copy)]
struct ArmConditionFailedBranchExchangePrefetchProfile {
    branch_exchange_instruction_address: u32,
    condition_failed_instruction_address: u32,
    post_condition_failed_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState,
    target_instruction_address: u32,
    expected_branch_exchange_cycle_count: u32,
    expected_condition_failed_cycle_count: u32,
}

#[derive(Clone, Copy)]
struct ThumbConditionFailedFallthroughPrefetchProfile {
    condition_failed_instruction_address: u32,
    first_fallthrough_instruction_address: u32,
    second_fallthrough_instruction_address: u32,
    post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState,
    post_condition_failed_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    post_first_fallthrough_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    expected_condition_failed_cycle_count: u32,
    expected_first_fallthrough_cycle_count: u32,
    expected_second_fallthrough_cycle_count: u32,
}

#[derive(Clone, Copy)]
struct ThumbConditionFailedBranchWithLinkPrefetchProfile {
    condition_failed_instruction_address: u32,
    branch_prefix_instruction_address: u32,
    branch_suffix_instruction_address: u32,
    post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState,
    post_condition_failed_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    post_branch_prefix_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    target_instruction_address: u32,
    expected_condition_failed_cycle_count: u32,
    expected_branch_prefix_cycle_count: u32,
    expected_branch_suffix_cycle_count: u32,
}

#[derive(Clone, Copy)]
struct ThumbConditionFailedBranchExchangePrefetchProfile {
    condition_failed_instruction_address: u32,
    branch_exchange_instruction_address: u32,
    post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState,
    post_condition_failed_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    target_instruction_address: u32,
    expected_condition_failed_cycle_count: u32,
    expected_branch_exchange_cycle_count: u32,
}

#[derive(Clone, Copy)]
struct ThumbConditionFailedProgramCounterWritePrefetchProfile {
    condition_failed_instruction_address: u32,
    program_counter_write_instruction_address: u32,
    post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState,
    post_condition_failed_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    target_instruction_address: u32,
    expected_condition_failed_cycle_count: u32,
    expected_program_counter_write_cycle_count: u32,
}

#[derive(Clone, Copy)]
struct ThumbConditionFailedProgramCounterLoadPrefetchProfile {
    condition_failed_instruction_address: u32,
    program_counter_load_instruction_address: u32,
    post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState,
    post_condition_failed_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    target_instruction_address: u32,
    transfer_word_count: u8,
    expected_condition_failed_cycle_count: u32,
    expected_program_counter_load_cycle_count: u32,
}

const SAME_BANK_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE: ArmConditionFailedBranchExchangePrefetchProfile =
    ArmConditionFailedBranchExchangePrefetchProfile {
        branch_exchange_instruction_address: 0x0800_0008,
        condition_failed_instruction_address: 0x0800_0004,
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 1)),
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 3),
        target_instruction_address: 0x0800_0020,
        expected_branch_exchange_cycle_count: 10,
        expected_condition_failed_cycle_count: 1,
    };

const ROM0_TO_ROM1_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE: ArmConditionFailedBranchExchangePrefetchProfile =
    ArmConditionFailedBranchExchangePrefetchProfile {
        branch_exchange_instruction_address: 0x09FF_FFFC,
        condition_failed_instruction_address: 0x09FF_FFF8,
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 1)),
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFF8, 3),
        target_instruction_address: 0x0A00_0020,
        expected_branch_exchange_cycle_count: 13,
        expected_condition_failed_cycle_count: 1,
    };

const ROM1_TO_ROM2_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE: ArmConditionFailedBranchExchangePrefetchProfile =
    ArmConditionFailedBranchExchangePrefetchProfile {
        branch_exchange_instruction_address: 0x0BFF_FFFC,
        condition_failed_instruction_address: 0x0BFF_FFF8,
        post_condition_failed_prefetch_state: None,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFF8, 2),
        target_instruction_address: 0x0C00_0020,
        expected_branch_exchange_cycle_count: 17,
        expected_condition_failed_cycle_count: 1,
    };

const SAME_BANK_THUMB_CONDITION_FAILED_FALLTHROUGH_PREFETCH_PROFILE: ThumbConditionFailedFallthroughPrefetchProfile =
    ThumbConditionFailedFallthroughPrefetchProfile {
        condition_failed_instruction_address: 0x0800_0002,
        first_fallthrough_instruction_address: 0x0800_0004,
        second_fallthrough_instruction_address: 0x0800_0006,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 2)),
        post_first_fallthrough_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0006, 1)),
        expected_condition_failed_cycle_count: 1,
        expected_first_fallthrough_cycle_count: 1,
        expected_second_fallthrough_cycle_count: 1,
    };

const ROM0_TO_ROM1_THUMB_CONDITION_FAILED_FALLTHROUGH_PREFETCH_PROFILE: ThumbConditionFailedFallthroughPrefetchProfile =
    ThumbConditionFailedFallthroughPrefetchProfile {
        condition_failed_instruction_address: 0x09FF_FFFC,
        first_fallthrough_instruction_address: 0x09FF_FFFE,
        second_fallthrough_instruction_address: 0x0A00_0000,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 2)),
        post_first_fallthrough_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 1)),
        expected_condition_failed_cycle_count: 1,
        expected_first_fallthrough_cycle_count: 1,
        expected_second_fallthrough_cycle_count: 1,
    };

const ROM1_TO_ROM2_THUMB_CONDITION_FAILED_FALLTHROUGH_PREFETCH_PROFILE: ThumbConditionFailedFallthroughPrefetchProfile =
    ThumbConditionFailedFallthroughPrefetchProfile {
        condition_failed_instruction_address: 0x0BFF_FFFC,
        first_fallthrough_instruction_address: 0x0BFF_FFFE,
        second_fallthrough_instruction_address: 0x0C00_0000,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 1)),
        post_first_fallthrough_prefetch_state: None,
        expected_condition_failed_cycle_count: 1,
        expected_first_fallthrough_cycle_count: 1,
        expected_second_fallthrough_cycle_count: 2,
    };

const SAME_BANK_THUMB_CONDITION_FAILED_BRANCH_WITH_LINK_PREFETCH_PROFILE: ThumbConditionFailedBranchWithLinkPrefetchProfile =
    ThumbConditionFailedBranchWithLinkPrefetchProfile {
        condition_failed_instruction_address: 0x0800_0002,
        branch_prefix_instruction_address: 0x0800_0004,
        branch_suffix_instruction_address: 0x0800_0006,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 2)),
        post_branch_prefix_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0006, 1)),
        target_instruction_address: 0x0800_0020,
        expected_condition_failed_cycle_count: 1,
        expected_branch_prefix_cycle_count: 1,
        expected_branch_suffix_cycle_count: 8,
    };

const ROM0_TO_ROM1_THUMB_CONDITION_FAILED_BRANCH_WITH_LINK_PREFETCH_PROFILE: ThumbConditionFailedBranchWithLinkPrefetchProfile =
    ThumbConditionFailedBranchWithLinkPrefetchProfile {
        condition_failed_instruction_address: 0x09FF_FFFC,
        branch_prefix_instruction_address: 0x09FF_FFFE,
        branch_suffix_instruction_address: 0x0A00_0000,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 2)),
        post_branch_prefix_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 1)),
        target_instruction_address: 0x0A00_0020,
        expected_condition_failed_cycle_count: 1,
        expected_branch_prefix_cycle_count: 1,
        expected_branch_suffix_cycle_count: 11,
    };

const ROM1_TO_ROM2_THUMB_CONDITION_FAILED_BRANCH_WITH_LINK_PREFETCH_PROFILE: ThumbConditionFailedBranchWithLinkPrefetchProfile =
    ThumbConditionFailedBranchWithLinkPrefetchProfile {
        condition_failed_instruction_address: 0x0BFF_FFFC,
        branch_prefix_instruction_address: 0x0BFF_FFFE,
        branch_suffix_instruction_address: 0x0C00_0000,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 1)),
        post_branch_prefix_prefetch_state: None,
        target_instruction_address: 0x0C00_0020,
        expected_condition_failed_cycle_count: 1,
        expected_branch_prefix_cycle_count: 1,
        expected_branch_suffix_cycle_count: 9,
    };

const SAME_BANK_THUMB_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE: ThumbConditionFailedBranchExchangePrefetchProfile =
    ThumbConditionFailedBranchExchangePrefetchProfile {
        condition_failed_instruction_address: 0x0800_0002,
        branch_exchange_instruction_address: 0x0800_0004,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 2)),
        target_instruction_address: 0x0800_0020,
        expected_condition_failed_cycle_count: 1,
        expected_branch_exchange_cycle_count: 14,
    };

const ROM0_TO_ROM1_THUMB_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE: ThumbConditionFailedBranchExchangePrefetchProfile =
    ThumbConditionFailedBranchExchangePrefetchProfile {
        condition_failed_instruction_address: 0x09FF_FFFC,
        branch_exchange_instruction_address: 0x09FF_FFFE,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 2)),
        target_instruction_address: 0x0A00_0020,
        expected_condition_failed_cycle_count: 1,
        expected_branch_exchange_cycle_count: 21,
    };

const ROM1_TO_ROM2_THUMB_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE: ThumbConditionFailedBranchExchangePrefetchProfile =
    ThumbConditionFailedBranchExchangePrefetchProfile {
        condition_failed_instruction_address: 0x0BFF_FFFC,
        branch_exchange_instruction_address: 0x0BFF_FFFE,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 1)),
        target_instruction_address: 0x0C00_0020,
        expected_condition_failed_cycle_count: 1,
        expected_branch_exchange_cycle_count: 12,
    };

const SAME_BANK_THUMB_CONDITION_FAILED_PROGRAM_COUNTER_WRITE_PREFETCH_PROFILE: ThumbConditionFailedProgramCounterWritePrefetchProfile =
    ThumbConditionFailedProgramCounterWritePrefetchProfile {
        condition_failed_instruction_address: 0x0800_0002,
        program_counter_write_instruction_address: 0x0800_0004,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 2)),
        target_instruction_address: 0x0800_0020,
        expected_condition_failed_cycle_count: 1,
        expected_program_counter_write_cycle_count: 8,
    };

const ROM0_TO_ROM1_THUMB_CONDITION_FAILED_PROGRAM_COUNTER_WRITE_PREFETCH_PROFILE: ThumbConditionFailedProgramCounterWritePrefetchProfile =
    ThumbConditionFailedProgramCounterWritePrefetchProfile {
        condition_failed_instruction_address: 0x09FF_FFFC,
        program_counter_write_instruction_address: 0x09FF_FFFE,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 2)),
        target_instruction_address: 0x0A00_0020,
        expected_condition_failed_cycle_count: 1,
        expected_program_counter_write_cycle_count: 11,
    };

const ROM1_TO_ROM2_THUMB_CONDITION_FAILED_PROGRAM_COUNTER_WRITE_PREFETCH_PROFILE: ThumbConditionFailedProgramCounterWritePrefetchProfile =
    ThumbConditionFailedProgramCounterWritePrefetchProfile {
        condition_failed_instruction_address: 0x0BFF_FFFC,
        program_counter_write_instruction_address: 0x0BFF_FFFE,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 1)),
        target_instruction_address: 0x0C00_0020,
        expected_condition_failed_cycle_count: 1,
        expected_program_counter_write_cycle_count: 8,
    };

const SAME_BANK_THUMB_CONDITION_FAILED_POP_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE: ThumbConditionFailedProgramCounterLoadPrefetchProfile =
    ThumbConditionFailedProgramCounterLoadPrefetchProfile {
        condition_failed_instruction_address: 0x0800_0002,
        program_counter_load_instruction_address: 0x0800_0004,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 2)),
        target_instruction_address: 0x0800_0020,
        transfer_word_count: LOAD_MULTIPLE_TRANSFER_WORD_COUNT as u8,
        expected_condition_failed_cycle_count: 1,
        expected_program_counter_load_cycle_count: 11,
    };

const ROM0_TO_ROM1_THUMB_CONDITION_FAILED_POP_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE: ThumbConditionFailedProgramCounterLoadPrefetchProfile =
    ThumbConditionFailedProgramCounterLoadPrefetchProfile {
        condition_failed_instruction_address: 0x09FF_FFFC,
        program_counter_load_instruction_address: 0x09FF_FFFE,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 2)),
        target_instruction_address: 0x0A00_0020,
        transfer_word_count: LOAD_MULTIPLE_TRANSFER_WORD_COUNT as u8,
        expected_condition_failed_cycle_count: 1,
        expected_program_counter_load_cycle_count: 18,
    };

const ROM1_TO_ROM2_THUMB_CONDITION_FAILED_POP_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE: ThumbConditionFailedProgramCounterLoadPrefetchProfile =
    ThumbConditionFailedProgramCounterLoadPrefetchProfile {
        condition_failed_instruction_address: 0x0BFF_FFFC,
        program_counter_load_instruction_address: 0x0BFF_FFFE,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 1)),
        target_instruction_address: 0x0C00_0020,
        transfer_word_count: LOAD_MULTIPLE_TRANSFER_WORD_COUNT as u8,
        expected_condition_failed_cycle_count: 1,
        expected_program_counter_load_cycle_count: 11,
    };

const SAME_BANK_THUMB_CONDITION_FAILED_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE: ThumbConditionFailedProgramCounterLoadPrefetchProfile =
    ThumbConditionFailedProgramCounterLoadPrefetchProfile {
        condition_failed_instruction_address: 0x0800_0002,
        program_counter_load_instruction_address: 0x0800_0004,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 2)),
        target_instruction_address: 0x0800_0020,
        transfer_word_count: EMPTY_BLOCK_TRANSFER_EFFECTIVE_WORD_COUNT as u8,
        expected_condition_failed_cycle_count: 1,
        expected_program_counter_load_cycle_count: 25,
    };

const ROM0_TO_ROM1_THUMB_CONDITION_FAILED_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE: ThumbConditionFailedProgramCounterLoadPrefetchProfile =
    ThumbConditionFailedProgramCounterLoadPrefetchProfile {
        condition_failed_instruction_address: 0x09FF_FFFC,
        program_counter_load_instruction_address: 0x09FF_FFFE,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 3),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 2)),
        target_instruction_address: 0x0A00_0020,
        transfer_word_count: EMPTY_BLOCK_TRANSFER_EFFECTIVE_WORD_COUNT as u8,
        expected_condition_failed_cycle_count: 1,
        expected_program_counter_load_cycle_count: 28,
    };

const ROM1_TO_ROM2_THUMB_CONDITION_FAILED_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE: ThumbConditionFailedProgramCounterLoadPrefetchProfile =
    ThumbConditionFailedProgramCounterLoadPrefetchProfile {
        condition_failed_instruction_address: 0x0BFF_FFFC,
        program_counter_load_instruction_address: 0x0BFF_FFFE,
        post_source_prefetch_state: GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2),
        post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 1)),
        target_instruction_address: 0x0C00_0020,
        transfer_word_count: EMPTY_BLOCK_TRANSFER_EFFECTIVE_WORD_COUNT as u8,
        expected_condition_failed_cycle_count: 1,
        expected_program_counter_load_cycle_count: 25,
    };

fn assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(
    execution_mode: ArmExecutionMode,
    data_address: u32,
    load_operation: bool,
) {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), TEST_WAITCNT)
        .unwrap();

    let instruction_access_width = match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    };
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, EWRAM_INSTRUCTION_ADDRESS, execution_mode, None);

    cycle_counter
        .record_load(&register_bank, EWRAM_INSTRUCTION_ADDRESS, instruction_access_width)
        .unwrap();
    if load_operation {
        cycle_counter
            .record_load(&register_bank, data_address, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, data_address + 4, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
    } else {
        cycle_counter
            .record_store(&register_bank, data_address, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_store(&register_bank, data_address + 4, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
    }
    cycle_counter
        .record_block_data_transfer_timing_correction(&register_bank, load_operation, LOAD_MULTIPLE_TRANSFER_WORD_COUNT as u8)
        .unwrap();
    cycle_counter
        .record_data_access_fetch_penalty(&register_bank)
        .unwrap();

    assert_eq!(
        cycle_counter.finish().total_cycle_count(),
        expected_game_pak_block_transfer_cycle_count(&register_bank, execution_mode, data_address, load_operation)
    );
}

fn expected_game_pak_block_transfer_cycle_count(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    data_address: u32,
    load_operation: bool,
) -> u32 {
    let instruction_access_width = match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    };
    let instruction_fetch_cycle_count = access_cycle_count(
        register_bank,
        EWRAM_INSTRUCTION_ADDRESS,
        instruction_access_width,
        GbaMachineArm7tdmiAccessSource::InstructionFetch,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    );
    let access_source = if load_operation {
        GbaMachineArm7tdmiAccessSource::DataLoad
    } else {
        GbaMachineArm7tdmiAccessSource::DataStore
    };
    let nonsequential_data_access_cycle_count = access_cycle_count(
        register_bank,
        data_address,
        Arm7tdmiMemoryAccessWidth::Word,
        access_source,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    );
    let sequential_data_access_cycle_count = access_cycle_count(
        register_bank,
        data_address,
        Arm7tdmiMemoryAccessWidth::Word,
        access_source,
        GbaMachineArm7tdmiAccessKind::Sequential,
    );
    let block_transfer_body_cycle_count = desired_block_data_transfer_body_cycle_count(
        nonsequential_data_access_cycle_count,
        sequential_data_access_cycle_count,
        LOAD_MULTIPLE_TRANSFER_WORD_COUNT,
        load_operation,
    )
    .unwrap();
    let post_data_fetch_penalty_cycle_count = instruction_fetch_waitstate_cycle_count(
        register_bank,
        data_address,
        instruction_access_width,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    )
    .saturating_sub(instruction_fetch_waitstate_cycle_count(
        register_bank,
        data_address,
        instruction_access_width,
        GbaMachineArm7tdmiAccessKind::Sequential,
    ));

    instruction_fetch_cycle_count + block_transfer_body_cycle_count + post_data_fetch_penalty_cycle_count
}

fn assert_empty_game_pak_block_transfer_cycle_count_matches_waitstate_region(
    execution_mode: ArmExecutionMode,
    data_address: u32,
    load_operation: bool,
) {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), TEST_WAITCNT)
        .unwrap();

    let instruction_access_width = match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    };
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, EWRAM_INSTRUCTION_ADDRESS, execution_mode, None);

    cycle_counter
        .record_load(&register_bank, EWRAM_INSTRUCTION_ADDRESS, instruction_access_width)
        .unwrap();
    if load_operation {
        cycle_counter
            .record_load(&register_bank, data_address, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
    } else {
        cycle_counter
            .record_store(&register_bank, data_address, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
    }
    cycle_counter
        .record_block_data_transfer_timing_correction(&register_bank, load_operation, EMPTY_BLOCK_TRANSFER_EFFECTIVE_WORD_COUNT as u8)
        .unwrap();
    cycle_counter
        .record_data_access_fetch_penalty(&register_bank)
        .unwrap();

    assert_eq!(
        cycle_counter.finish().total_cycle_count(),
        expected_empty_game_pak_block_transfer_cycle_count(&register_bank, execution_mode, data_address, load_operation)
    );
}

fn expected_empty_game_pak_block_transfer_cycle_count(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    data_address: u32,
    load_operation: bool,
) -> u32 {
    let instruction_access_width = match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    };
    let instruction_fetch_cycle_count = access_cycle_count(
        register_bank,
        EWRAM_INSTRUCTION_ADDRESS,
        instruction_access_width,
        GbaMachineArm7tdmiAccessSource::InstructionFetch,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    );
    let access_source = if load_operation {
        GbaMachineArm7tdmiAccessSource::DataLoad
    } else {
        GbaMachineArm7tdmiAccessSource::DataStore
    };
    let nonsequential_data_access_cycle_count = access_cycle_count(
        register_bank,
        data_address,
        Arm7tdmiMemoryAccessWidth::Word,
        access_source,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    );
    let sequential_data_access_cycle_count = access_cycle_count(
        register_bank,
        data_address,
        Arm7tdmiMemoryAccessWidth::Word,
        access_source,
        GbaMachineArm7tdmiAccessKind::Sequential,
    );
    let block_transfer_body_cycle_count = desired_block_data_transfer_body_cycle_count(
        nonsequential_data_access_cycle_count,
        sequential_data_access_cycle_count,
        EMPTY_BLOCK_TRANSFER_EFFECTIVE_WORD_COUNT,
        load_operation,
    )
    .unwrap();
    let post_data_fetch_penalty_cycle_count = instruction_fetch_waitstate_cycle_count(
        register_bank,
        data_address,
        instruction_access_width,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    )
    .saturating_sub(instruction_fetch_waitstate_cycle_count(
        register_bank,
        data_address,
        instruction_access_width,
        GbaMachineArm7tdmiAccessKind::Sequential,
    ));

    instruction_fetch_cycle_count + block_transfer_body_cycle_count + post_data_fetch_penalty_cycle_count
}

fn assert_buffered_empty_store_multiple_prefetch_overlap(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    expected_total_cycle_count: u32,
    expected_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
) {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), PREFETCHED_TEST_WAITCNT)
        .unwrap();

    let instruction_access_width = match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    };
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, instruction_address, execution_mode, None);

    cycle_counter.buffer_block_transfer_prefetch_overlap();
    cycle_counter
        .record_load(&register_bank, instruction_address, instruction_access_width)
        .unwrap();
    cycle_counter
        .record_store(&register_bank, NON_ROM_BLOCK_TRANSFER_DATA_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_block_data_transfer_timing_correction(&register_bank, false, EMPTY_BLOCK_TRANSFER_EFFECTIVE_WORD_COUNT as u8)
        .unwrap();
    cycle_counter
        .record_data_access_fetch_penalty(&register_bank)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), expected_total_cycle_count);
    assert_eq!(timing_outcome.game_pak_prefetch_state(), expected_prefetch_state);
}

fn assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(profile: ArmConditionFailedBranchExchangePrefetchProfile) {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), CONDITION_FAILED_PREFETCHED_TEST_WAITCNT)
        .unwrap();

    let mut condition_failed_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.condition_failed_instruction_address,
        ArmExecutionMode::Arm,
        Some(profile.post_source_prefetch_state),
    );
    condition_failed_cycle_counter
        .record_load(&register_bank, profile.condition_failed_instruction_address, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    let condition_failed_timing_outcome = condition_failed_cycle_counter.finish();

    assert_eq!(
        condition_failed_timing_outcome.total_cycle_count(),
        profile.expected_condition_failed_cycle_count
    );
    assert_eq!(
        condition_failed_timing_outcome.game_pak_prefetch_state(),
        profile.post_condition_failed_prefetch_state
    );

    let mut branch_exchange_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.branch_exchange_instruction_address,
        ArmExecutionMode::Arm,
        profile.post_condition_failed_prefetch_state,
    );
    branch_exchange_cycle_counter
        .record_load(&register_bank, profile.branch_exchange_instruction_address, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    branch_exchange_cycle_counter
        .record_control_transfer_pipeline_refill(&register_bank, profile.target_instruction_address, ArmExecutionMode::Thumb)
        .unwrap();

    let branch_exchange_timing_outcome = branch_exchange_cycle_counter.finish();

    assert_eq!(branch_exchange_timing_outcome.total_cycle_count(), profile.expected_branch_exchange_cycle_count);
    assert_eq!(branch_exchange_timing_outcome.game_pak_prefetch_state(), None);
}

fn assert_condition_failed_thumb_prefetch_carries_into_fallthrough(profile: ThumbConditionFailedFallthroughPrefetchProfile) {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), CONDITION_FAILED_PREFETCHED_TEST_WAITCNT)
        .unwrap();

    let mut condition_failed_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.condition_failed_instruction_address,
        ArmExecutionMode::Thumb,
        Some(profile.post_source_prefetch_state),
    );
    condition_failed_cycle_counter
        .record_load(
            &register_bank,
            profile.condition_failed_instruction_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
        )
        .unwrap();

    let condition_failed_timing_outcome = condition_failed_cycle_counter.finish();

    assert_eq!(
        condition_failed_timing_outcome.total_cycle_count(),
        profile.expected_condition_failed_cycle_count
    );
    assert_eq!(
        condition_failed_timing_outcome.game_pak_prefetch_state(),
        profile.post_condition_failed_prefetch_state
    );

    let mut first_fallthrough_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.first_fallthrough_instruction_address,
        ArmExecutionMode::Thumb,
        profile.post_condition_failed_prefetch_state,
    );
    first_fallthrough_cycle_counter
        .record_load(
            &register_bank,
            profile.first_fallthrough_instruction_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
        )
        .unwrap();

    let first_fallthrough_timing_outcome = first_fallthrough_cycle_counter.finish();

    assert_eq!(
        first_fallthrough_timing_outcome.total_cycle_count(),
        profile.expected_first_fallthrough_cycle_count
    );
    assert_eq!(
        first_fallthrough_timing_outcome.game_pak_prefetch_state(),
        profile.post_first_fallthrough_prefetch_state
    );

    let mut second_fallthrough_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.second_fallthrough_instruction_address,
        ArmExecutionMode::Thumb,
        profile.post_first_fallthrough_prefetch_state,
    );
    second_fallthrough_cycle_counter
        .record_load(
            &register_bank,
            profile.second_fallthrough_instruction_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
        )
        .unwrap();

    let second_fallthrough_timing_outcome = second_fallthrough_cycle_counter.finish();

    assert_eq!(
        second_fallthrough_timing_outcome.total_cycle_count(),
        profile.expected_second_fallthrough_cycle_count
    );
    assert_eq!(second_fallthrough_timing_outcome.game_pak_prefetch_state(), None);
}

fn assert_condition_failed_thumb_prefetch_carries_into_following_branch_with_link(profile: ThumbConditionFailedBranchWithLinkPrefetchProfile) {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), CONDITION_FAILED_PREFETCHED_TEST_WAITCNT)
        .unwrap();

    let mut condition_failed_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.condition_failed_instruction_address,
        ArmExecutionMode::Thumb,
        Some(profile.post_source_prefetch_state),
    );
    condition_failed_cycle_counter
        .record_load(
            &register_bank,
            profile.condition_failed_instruction_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
        )
        .unwrap();

    let condition_failed_timing_outcome = condition_failed_cycle_counter.finish();

    assert_eq!(
        condition_failed_timing_outcome.total_cycle_count(),
        profile.expected_condition_failed_cycle_count
    );
    assert_eq!(
        condition_failed_timing_outcome.game_pak_prefetch_state(),
        profile.post_condition_failed_prefetch_state
    );

    let mut branch_prefix_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.branch_prefix_instruction_address,
        ArmExecutionMode::Thumb,
        profile.post_condition_failed_prefetch_state,
    );
    branch_prefix_cycle_counter
        .record_load(&register_bank, profile.branch_prefix_instruction_address, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();

    let branch_prefix_timing_outcome = branch_prefix_cycle_counter.finish();

    assert_eq!(branch_prefix_timing_outcome.total_cycle_count(), profile.expected_branch_prefix_cycle_count);
    assert_eq!(
        branch_prefix_timing_outcome.game_pak_prefetch_state(),
        profile.post_branch_prefix_prefetch_state
    );

    let mut branch_suffix_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.branch_suffix_instruction_address,
        ArmExecutionMode::Thumb,
        profile.post_branch_prefix_prefetch_state,
    );
    branch_suffix_cycle_counter
        .record_load(&register_bank, profile.branch_suffix_instruction_address, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    branch_suffix_cycle_counter
        .record_control_transfer_pipeline_refill(&register_bank, profile.target_instruction_address, ArmExecutionMode::Thumb)
        .unwrap();

    let branch_suffix_timing_outcome = branch_suffix_cycle_counter.finish();

    assert_eq!(branch_suffix_timing_outcome.total_cycle_count(), profile.expected_branch_suffix_cycle_count);
    assert_eq!(branch_suffix_timing_outcome.game_pak_prefetch_state(), None);
}

fn assert_condition_failed_thumb_prefetch_carries_into_following_branch_exchange(profile: ThumbConditionFailedBranchExchangePrefetchProfile) {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), CONDITION_FAILED_PREFETCHED_TEST_WAITCNT)
        .unwrap();

    let mut condition_failed_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.condition_failed_instruction_address,
        ArmExecutionMode::Thumb,
        Some(profile.post_source_prefetch_state),
    );
    condition_failed_cycle_counter
        .record_load(
            &register_bank,
            profile.condition_failed_instruction_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
        )
        .unwrap();

    let condition_failed_timing_outcome = condition_failed_cycle_counter.finish();

    assert_eq!(
        condition_failed_timing_outcome.total_cycle_count(),
        profile.expected_condition_failed_cycle_count
    );
    assert_eq!(
        condition_failed_timing_outcome.game_pak_prefetch_state(),
        profile.post_condition_failed_prefetch_state
    );

    let mut branch_exchange_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.branch_exchange_instruction_address,
        ArmExecutionMode::Thumb,
        profile.post_condition_failed_prefetch_state,
    );
    branch_exchange_cycle_counter
        .record_load(&register_bank, profile.branch_exchange_instruction_address, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    branch_exchange_cycle_counter
        .record_control_transfer_pipeline_refill(&register_bank, profile.target_instruction_address, ArmExecutionMode::Arm)
        .unwrap();

    let branch_exchange_timing_outcome = branch_exchange_cycle_counter.finish();

    assert_eq!(branch_exchange_timing_outcome.total_cycle_count(), profile.expected_branch_exchange_cycle_count);
    assert_eq!(branch_exchange_timing_outcome.game_pak_prefetch_state(), None);
}

fn assert_condition_failed_thumb_prefetch_carries_into_following_program_counter_write(profile: ThumbConditionFailedProgramCounterWritePrefetchProfile) {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), CONDITION_FAILED_PREFETCHED_TEST_WAITCNT)
        .unwrap();

    let mut condition_failed_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.condition_failed_instruction_address,
        ArmExecutionMode::Thumb,
        Some(profile.post_source_prefetch_state),
    );
    condition_failed_cycle_counter
        .record_load(
            &register_bank,
            profile.condition_failed_instruction_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
        )
        .unwrap();

    let condition_failed_timing_outcome = condition_failed_cycle_counter.finish();

    assert_eq!(
        condition_failed_timing_outcome.total_cycle_count(),
        profile.expected_condition_failed_cycle_count
    );
    assert_eq!(
        condition_failed_timing_outcome.game_pak_prefetch_state(),
        profile.post_condition_failed_prefetch_state
    );

    let mut program_counter_write_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.program_counter_write_instruction_address,
        ArmExecutionMode::Thumb,
        profile.post_condition_failed_prefetch_state,
    );
    program_counter_write_cycle_counter
        .record_load(
            &register_bank,
            profile.program_counter_write_instruction_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
        )
        .unwrap();
    program_counter_write_cycle_counter
        .record_control_transfer_pipeline_refill(&register_bank, profile.target_instruction_address, ArmExecutionMode::Thumb)
        .unwrap();

    let program_counter_write_timing_outcome = program_counter_write_cycle_counter.finish();

    assert_eq!(
        program_counter_write_timing_outcome.total_cycle_count(),
        profile.expected_program_counter_write_cycle_count
    );
    assert_eq!(program_counter_write_timing_outcome.game_pak_prefetch_state(), None);
}

fn assert_condition_failed_thumb_prefetch_carries_into_following_program_counter_load(profile: ThumbConditionFailedProgramCounterLoadPrefetchProfile) {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), CONDITION_FAILED_PREFETCHED_TEST_WAITCNT)
        .unwrap();

    let mut condition_failed_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.condition_failed_instruction_address,
        ArmExecutionMode::Thumb,
        Some(profile.post_source_prefetch_state),
    );
    condition_failed_cycle_counter
        .record_load(
            &register_bank,
            profile.condition_failed_instruction_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
        )
        .unwrap();

    let condition_failed_timing_outcome = condition_failed_cycle_counter.finish();

    assert_eq!(
        condition_failed_timing_outcome.total_cycle_count(),
        profile.expected_condition_failed_cycle_count
    );
    assert_eq!(
        condition_failed_timing_outcome.game_pak_prefetch_state(),
        profile.post_condition_failed_prefetch_state
    );

    let mut program_counter_load_cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        profile.program_counter_load_instruction_address,
        ArmExecutionMode::Thumb,
        profile.post_condition_failed_prefetch_state,
    );
    program_counter_load_cycle_counter.buffer_block_transfer_prefetch_overlap();
    program_counter_load_cycle_counter
        .record_load(
            &register_bank,
            profile.program_counter_load_instruction_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
        )
        .unwrap();
    program_counter_load_cycle_counter
        .record_load(&register_bank, NON_ROM_BLOCK_TRANSFER_DATA_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    if profile.transfer_word_count > 1 {
        program_counter_load_cycle_counter
            .record_load(&register_bank, NON_ROM_BLOCK_TRANSFER_DATA_ADDRESS + 4, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
    }
    program_counter_load_cycle_counter
        .record_block_data_transfer_timing_correction(&register_bank, true, profile.transfer_word_count)
        .unwrap();
    program_counter_load_cycle_counter
        .record_control_transfer_pipeline_refill(&register_bank, profile.target_instruction_address, ArmExecutionMode::Thumb)
        .unwrap();

    let program_counter_load_timing_outcome = program_counter_load_cycle_counter.finish();

    assert_eq!(
        program_counter_load_timing_outcome.total_cycle_count(),
        profile.expected_program_counter_load_cycle_count
    );
    assert_eq!(program_counter_load_timing_outcome.game_pak_prefetch_state(), None);
}

fn assert_buffered_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    target_instruction_address: u32,
    target_execution_mode: ArmExecutionMode,
) {
    assert_buffered_load_multiple_program_counter_control_transfer_prefetch_overlap(
        execution_mode,
        instruction_address,
        EMPTY_BLOCK_TRANSFER_EFFECTIVE_WORD_COUNT as u8,
        target_instruction_address,
        target_execution_mode,
    );
}

fn assert_buffered_non_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    target_instruction_address: u32,
    target_execution_mode: ArmExecutionMode,
) {
    assert_buffered_load_multiple_program_counter_control_transfer_prefetch_overlap(
        execution_mode,
        instruction_address,
        LOAD_MULTIPLE_TRANSFER_WORD_COUNT as u8,
        target_instruction_address,
        target_execution_mode,
    );
}

fn assert_buffered_load_multiple_program_counter_control_transfer_prefetch_overlap(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    transfer_word_count: u8,
    target_instruction_address: u32,
    target_execution_mode: ArmExecutionMode,
) {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), PREFETCHED_TEST_WAITCNT)
        .unwrap();

    let instruction_access_width = match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    };
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, instruction_address, execution_mode, None);

    cycle_counter.buffer_block_transfer_prefetch_overlap();
    cycle_counter
        .record_load(&register_bank, instruction_address, instruction_access_width)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, NON_ROM_BLOCK_TRANSFER_DATA_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    if transfer_word_count > 1 {
        cycle_counter
            .record_load(&register_bank, NON_ROM_BLOCK_TRANSFER_DATA_ADDRESS + 4, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
    }
    cycle_counter
        .record_block_data_transfer_timing_correction(&register_bank, true, transfer_word_count)
        .unwrap();
    cycle_counter
        .record_control_transfer_pipeline_refill(&register_bank, target_instruction_address, target_execution_mode)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(
        timing_outcome.total_cycle_count(),
        expected_buffered_load_multiple_program_counter_control_transfer_cycle_count(
            &register_bank,
            execution_mode,
            instruction_address,
            transfer_word_count,
            target_instruction_address,
            target_execution_mode,
        )
    );
    assert_eq!(timing_outcome.game_pak_prefetch_state(), None);
}

fn expected_buffered_load_multiple_program_counter_control_transfer_cycle_count(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    transfer_word_count: u8,
    target_instruction_address: u32,
    target_execution_mode: ArmExecutionMode,
) -> u32 {
    let instruction_access_width = match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    };
    let converted_instruction_fetch_cycle_count = access_cycle_count(
        register_bank,
        instruction_address,
        instruction_access_width,
        GbaMachineArm7tdmiAccessSource::InstructionFetch,
        GbaMachineArm7tdmiAccessKind::Sequential,
    );
    let nonsequential_data_access_cycle_count = access_cycle_count(
        register_bank,
        NON_ROM_BLOCK_TRANSFER_DATA_ADDRESS,
        Arm7tdmiMemoryAccessWidth::Word,
        GbaMachineArm7tdmiAccessSource::DataLoad,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    );
    let sequential_data_access_cycle_count = access_cycle_count(
        register_bank,
        NON_ROM_BLOCK_TRANSFER_DATA_ADDRESS,
        Arm7tdmiMemoryAccessWidth::Word,
        GbaMachineArm7tdmiAccessSource::DataLoad,
        GbaMachineArm7tdmiAccessKind::Sequential,
    );
    let block_transfer_body_cycle_count = desired_block_data_transfer_body_cycle_count(
        nonsequential_data_access_cycle_count,
        sequential_data_access_cycle_count,
        u32::from(transfer_word_count),
        true,
    )
    .unwrap();
    let overlap_progress = prefetch_overlap_progress(
        register_bank,
        instruction_address.wrapping_add(instruction_access_width.byte_count()),
        block_transfer_body_cycle_count,
        game_pak_prefetch_capacity_halfword_count(),
    )
    .unwrap();
    let additional_overlap_cycle_count = overlap_progress
        .required_overlap_cycle_count
        .saturating_sub(block_transfer_body_cycle_count);
    let refill_access_width = match target_execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    };
    let refill_cycle_count = instruction_fetch_access_cycle_count(
        register_bank,
        target_instruction_address,
        refill_access_width,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    )
    .checked_add(instruction_fetch_access_cycle_count(
        register_bank,
        target_instruction_address.wrapping_add(refill_access_width.byte_count()),
        refill_access_width,
        GbaMachineArm7tdmiAccessKind::Sequential,
    ))
    .unwrap();

    converted_instruction_fetch_cycle_count + block_transfer_body_cycle_count + additional_overlap_cycle_count.saturating_mul(2) + refill_cycle_count
}

#[test]
fn counts_default_ewram_instruction_fetch_cycles() {
    let register_bank = GbaIoRegisterBank::new();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_00C0, ArmExecutionMode::Arm, None);

    cycle_counter
        .record_load(&register_bank, 0x0200_00C0, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    assert_eq!(cycle_counter.finish().total_cycle_count(), 6);
}

#[test]
fn counts_waitcnt_adjusted_game_pak_fetch_cycles() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Arm, None);

    cycle_counter
        .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    assert_eq!(cycle_counter.finish().total_cycle_count(), 6);
}

#[test]
fn counts_control_transfer_pipeline_refill_cycles_for_arm_game_pak_targets() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
        .unwrap();
    let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::Sequential, 0x0800_0000, ArmExecutionMode::Arm, None);

    cycle_counter
        .record_control_transfer_pipeline_refill(&register_bank, 0x0800_0000, ArmExecutionMode::Arm)
        .unwrap();

    assert_eq!(cycle_counter.finish().total_cycle_count(), 10);
}

#[test]
fn clears_remaining_arm_prefetch_queue_when_control_transfer_refills_the_thumb_pipeline() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        0x0800_0004,
        ArmExecutionMode::Arm,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 4)),
    );

    cycle_counter
        .record_load(&register_bank, 0x0800_0004, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_control_transfer_pipeline_refill(&register_bank, 0x0800_0020, ArmExecutionMode::Thumb)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 7);
    assert_eq!(timing_outcome.game_pak_prefetch_state(), None);
}

#[test]
fn clears_remaining_thumb_prefetch_queue_when_control_transfer_refills_the_arm_pipeline() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        0x0800_0002,
        ArmExecutionMode::Thumb,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, 4)),
    );

    cycle_counter
        .record_load(&register_bank, 0x0800_0002, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    cycle_counter
        .record_control_transfer_pipeline_refill(&register_bank, 0x0800_0020, ArmExecutionMode::Arm)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 11);
    assert_eq!(timing_outcome.game_pak_prefetch_state(), None);
}

#[test]
fn converts_non_rom_load_stalls_into_future_thumb_prefetch_credit() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Thumb, None);

    cycle_counter
        .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 9);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, 6)),
    );
}

#[test]
fn extends_an_existing_thumb_prefetch_queue_without_exceeding_hardware_capacity() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        0x0800_0002,
        ArmExecutionMode::Thumb,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, 7)),
    );

    cycle_counter
        .record_load(&register_bank, 0x0800_0002, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 8);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 8)),
    );
}

#[test]
fn discards_stale_thumb_prefetch_state_before_banking_new_overlap_credit() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        0x0800_0002,
        ArmExecutionMode::Thumb,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0006, 4)),
    );

    cycle_counter
        .record_load(&register_bank, 0x0800_0002, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 9);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 6)),
    );
}

#[test]
fn limits_thumb_prefetch_queue_expansion_when_overlap_crosses_into_a_slower_game_pak_waitstate_region() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x09FF_FFFC, ArmExecutionMode::Thumb, None);

    cycle_counter
        .record_load(&register_bank, 0x09FF_FFFC, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 12);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFE, 3)),
    );
}

#[test]
fn limits_arm_prefetch_queue_expansion_when_overlap_crosses_into_a_slower_game_pak_waitstate_region() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x09FF_FFF8, ArmExecutionMode::Arm, None);

    cycle_counter
        .record_load(&register_bank, 0x09FF_FFF8, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 11);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFC, 3)),
    );
}

#[test]
fn extends_existing_thumb_prefetch_credit_using_the_waitstate_of_the_next_boundary_crossing_halfword() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        0x09FF_FFFC,
        ArmExecutionMode::Thumb,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFC, 3)),
    );

    cycle_counter
        .record_load(&register_bank, 0x09FF_FFFC, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 10);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFE, 4)),
    );
}

#[test]
fn extends_existing_arm_prefetch_credit_using_the_waitstate_of_the_next_boundary_crossing_halfword() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        0x09FF_FFF8,
        ArmExecutionMode::Arm,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFF8, 4)),
    );

    cycle_counter
        .record_load(&register_bank, 0x09FF_FFF8, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 10);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFC, 4)),
    );
}

#[test]
fn extends_existing_arm_prefetch_credit_across_a_faster_rom1_to_rom2_waitstate_boundary() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        0x0BFF_FFF8,
        ArmExecutionMode::Arm,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0BFF_FFF8, 4)),
    );

    cycle_counter
        .record_load(&register_bank, 0x0BFF_FFF8, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 8);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0BFF_FFFC, 8)),
    );
}

#[test]
fn extends_existing_thumb_prefetch_credit_across_a_faster_rom1_to_rom2_waitstate_boundary() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
        GbaMachineArm7tdmiFetchKind::Sequential,
        0x0BFF_FFFC,
        ArmExecutionMode::Thumb,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0BFF_FFFC, 3)),
    );

    cycle_counter
        .record_load(&register_bank, 0x0BFF_FFFC, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 8);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0BFF_FFFE, 8)),
    );
}

#[test]
fn extends_internal_wait_cycles_to_cover_the_first_arm_prefetched_halfword() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Arm, None);

    cycle_counter
        .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_prefetchable_wait_cycles(&register_bank, 1)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 6);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 1)),
    );
}

#[test]
fn extends_internal_wait_cycles_to_cover_the_first_thumb_prefetched_halfword() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Thumb, None);

    cycle_counter
        .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    cycle_counter
        .record_prefetchable_wait_cycles(&register_bank, 1)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 4);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, 1)),
    );
}

#[test]
fn extends_non_rom_store_cycles_to_cover_the_first_thumb_prefetched_halfword() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4404)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Thumb, None);

    cycle_counter
        .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    cycle_counter
        .record_store(&register_bank, 0x0400_0204, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 6);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, 1)),
    );
}

#[test]
fn extends_non_rom_store_cycles_to_cover_the_first_arm_prefetched_halfword() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4404)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Arm, None);

    cycle_counter
        .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_store(&register_bank, 0x0400_0204, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 9);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 1)),
    );
}

#[test]
fn corrects_arm_game_pak_store_multiple_cycles_to_the_mgba_block_transfer_body() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_0000, ArmExecutionMode::Arm, None);

    cycle_counter
        .record_load(&register_bank, 0x0200_0000, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_store(&register_bank, 0x0800_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_store(&register_bank, 0x0800_0104, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_block_data_transfer_timing_correction(&register_bank, false, 2)
        .unwrap();
    cycle_counter
        .record_data_access_fetch_penalty(&register_bank)
        .unwrap();

    assert_eq!(cycle_counter.finish().total_cycle_count(), 14);
}

#[test]
fn corrects_arm_game_pak_load_multiple_cycles_to_the_mgba_block_transfer_body() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_0000, ArmExecutionMode::Arm, None);

    cycle_counter
        .record_load(&register_bank, 0x0200_0000, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0800_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0800_0104, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_block_data_transfer_timing_correction(&register_bank, true, 2)
        .unwrap();
    cycle_counter
        .record_data_access_fetch_penalty(&register_bank)
        .unwrap();

    assert_eq!(cycle_counter.finish().total_cycle_count(), 15);
}

#[test]
fn corrects_arm_game_pak_load_multiple_cycles_to_the_waitstate1_block_transfer_body() {
    assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_1_DATA_ADDRESS, true);
}

#[test]
fn corrects_arm_game_pak_load_multiple_cycles_to_the_waitstate2_block_transfer_body() {
    assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_2_DATA_ADDRESS, true);
}

#[test]
fn corrects_arm_game_pak_store_multiple_cycles_to_the_waitstate1_block_transfer_body() {
    assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_1_DATA_ADDRESS, false);
}

#[test]
fn corrects_arm_game_pak_store_multiple_cycles_to_the_waitstate2_block_transfer_body() {
    assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_2_DATA_ADDRESS, false);
}

#[test]
fn corrects_thumb_game_pak_store_multiple_cycles_to_keep_the_thumb_post_penalty() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_0000, ArmExecutionMode::Thumb, None);

    cycle_counter
        .record_load(&register_bank, 0x0200_0000, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    cycle_counter
        .record_store(&register_bank, 0x0800_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_store(&register_bank, 0x0800_0104, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_block_data_transfer_timing_correction(&register_bank, false, 2)
        .unwrap();
    cycle_counter
        .record_data_access_fetch_penalty(&register_bank)
        .unwrap();

    assert_eq!(cycle_counter.finish().total_cycle_count(), 11);
}

#[test]
fn corrects_thumb_game_pak_load_multiple_cycles_to_the_waitstate1_block_transfer_body() {
    assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_1_DATA_ADDRESS, true);
}

#[test]
fn corrects_thumb_game_pak_load_multiple_cycles_to_the_waitstate2_block_transfer_body() {
    assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_2_DATA_ADDRESS, true);
}

#[test]
fn corrects_thumb_game_pak_store_multiple_cycles_to_the_waitstate1_block_transfer_body() {
    assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_1_DATA_ADDRESS, false);
}

#[test]
fn corrects_thumb_game_pak_store_multiple_cycles_to_the_waitstate2_block_transfer_body() {
    assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_2_DATA_ADDRESS, false);
}

#[test]
fn corrects_empty_arm_game_pak_load_multiple_lists_to_the_waitstate1_effective_sixteen_word_body() {
    assert_empty_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_1_DATA_ADDRESS, true);
}

#[test]
fn corrects_empty_arm_game_pak_load_multiple_lists_to_the_waitstate2_effective_sixteen_word_body() {
    assert_empty_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_2_DATA_ADDRESS, true);
}

#[test]
fn corrects_empty_arm_game_pak_store_multiple_lists_to_the_waitstate1_effective_sixteen_word_body() {
    assert_empty_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_1_DATA_ADDRESS, false);
}

#[test]
fn corrects_empty_arm_game_pak_store_multiple_lists_to_the_waitstate2_effective_sixteen_word_body() {
    assert_empty_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_2_DATA_ADDRESS, false);
}

#[test]
fn corrects_empty_thumb_game_pak_load_multiple_lists_to_the_effective_sixteen_word_body() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_0000, ArmExecutionMode::Thumb, None);

    cycle_counter
        .record_load(&register_bank, 0x0200_0000, Arm7tdmiMemoryAccessWidth::Halfword)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0800_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_block_data_transfer_timing_correction(&register_bank, true, 16)
        .unwrap();
    cycle_counter
        .record_data_access_fetch_penalty(&register_bank)
        .unwrap();

    assert_eq!(cycle_counter.finish().total_cycle_count(), 68);
}

#[test]
fn corrects_empty_thumb_game_pak_load_multiple_lists_to_the_waitstate1_effective_sixteen_word_body() {
    assert_empty_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_1_DATA_ADDRESS, true);
}

#[test]
fn corrects_empty_thumb_game_pak_load_multiple_lists_to_the_waitstate2_effective_sixteen_word_body() {
    assert_empty_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_2_DATA_ADDRESS, true);
}

#[test]
fn corrects_empty_thumb_game_pak_store_multiple_lists_to_the_waitstate1_effective_sixteen_word_body() {
    assert_empty_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_1_DATA_ADDRESS, false);
}

#[test]
fn corrects_empty_thumb_game_pak_store_multiple_lists_to_the_waitstate2_effective_sixteen_word_body() {
    assert_empty_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_2_DATA_ADDRESS, false);
}

#[test]
fn buffers_arm_iwram_load_multiple_prefetch_overlap_until_the_corrected_block_body_is_known() {
    let mut register_bank = GbaIoRegisterBank::new();
    register_bank
        .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4404)
        .unwrap();
    let mut cycle_counter =
        GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Arm, None);

    cycle_counter.buffer_block_transfer_prefetch_overlap();
    cycle_counter
        .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0300_0100, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_load(&register_bank, 0x0300_0104, Arm7tdmiMemoryAccessWidth::Word)
        .unwrap();
    cycle_counter
        .record_block_data_transfer_timing_correction(&register_bank, true, 2)
        .unwrap();

    let timing_outcome = cycle_counter.finish();

    assert_eq!(timing_outcome.total_cycle_count(), 9);
    assert_eq!(
        timing_outcome.game_pak_prefetch_state(),
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 1)),
    );
}

#[test]
fn buffers_arm_same_bank_empty_store_multiple_prefetch_overlap_until_the_effective_sixteen_word_body_is_known() {
    assert_buffered_empty_store_multiple_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x0800_0000,
        20,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 8)),
    );
}

#[test]
fn buffers_thumb_same_bank_empty_store_multiple_prefetch_overlap_until_the_effective_sixteen_word_body_is_known() {
    assert_buffered_empty_store_multiple_prefetch_overlap(
        ArmExecutionMode::Thumb,
        0x0800_0000,
        18,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, 8)),
    );
}

#[test]
fn buffers_arm_rom0_to_rom1_empty_store_multiple_prefetch_overlap_until_the_effective_sixteen_word_body_is_known() {
    assert_buffered_empty_store_multiple_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x09FF_FFF8,
        26,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFC, 6)),
    );
}

#[test]
fn buffers_thumb_rom0_to_rom1_empty_store_multiple_prefetch_overlap_until_the_effective_sixteen_word_body_is_known() {
    assert_buffered_empty_store_multiple_prefetch_overlap(
        ArmExecutionMode::Thumb,
        0x09FF_FFFC,
        22,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFE, 5)),
    );
}

#[test]
fn buffers_arm_rom1_to_rom2_empty_store_multiple_prefetch_overlap_until_the_effective_sixteen_word_body_is_known() {
    assert_buffered_empty_store_multiple_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x0BFF_FFF8,
        26,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0BFF_FFFC, 8)),
    );
}

#[test]
fn buffers_thumb_rom1_to_rom2_empty_store_multiple_prefetch_overlap_until_the_effective_sixteen_word_body_is_known() {
    assert_buffered_empty_store_multiple_prefetch_overlap(
        ArmExecutionMode::Thumb,
        0x0BFF_FFFC,
        21,
        Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0BFF_FFFE, 8)),
    );
}

#[test]
fn buffers_arm_same_bank_empty_load_multiple_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x0800_0000,
        0x0800_0020,
        ArmExecutionMode::Arm,
    );
}

#[test]
fn buffers_thumb_same_bank_empty_load_multiple_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Thumb,
        0x0800_0000,
        0x0800_0020,
        ArmExecutionMode::Thumb,
    );
}

#[test]
fn buffers_arm_rom0_to_rom1_empty_load_multiple_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x09FF_FFF8,
        0x0A00_0000,
        ArmExecutionMode::Arm,
    );
}

#[test]
fn buffers_thumb_rom0_to_rom1_empty_load_multiple_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Thumb,
        0x09FF_FFFC,
        0x0A00_0000,
        ArmExecutionMode::Thumb,
    );
}

#[test]
fn buffers_arm_rom1_to_rom2_empty_load_multiple_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x0BFF_FFF8,
        0x0C00_0000,
        ArmExecutionMode::Arm,
    );
}

#[test]
fn buffers_arm_same_bank_non_empty_load_multiple_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_non_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x0800_0000,
        0x0800_0020,
        ArmExecutionMode::Arm,
    );
}

#[test]
fn buffers_arm_rom0_to_rom1_non_empty_load_multiple_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_non_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x09FF_FFF8,
        0x0A00_0000,
        ArmExecutionMode::Arm,
    );
}

#[test]
fn buffers_arm_rom1_to_rom2_non_empty_load_multiple_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_non_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x0BFF_FFF8,
        0x0C00_0000,
        ArmExecutionMode::Arm,
    );
}

#[test]
fn buffers_thumb_rom1_to_rom2_empty_load_multiple_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Thumb,
        0x0BFF_FFFC,
        0x0C00_0000,
        ArmExecutionMode::Thumb,
    );
}

#[test]
fn buffers_thumb_same_bank_pop_program_counter_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_non_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Thumb,
        0x0800_0000,
        0x0800_0020,
        ArmExecutionMode::Thumb,
    );
}

#[test]
fn buffers_thumb_rom0_to_rom1_pop_program_counter_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_non_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Thumb,
        0x09FF_FFFC,
        0x0A00_0000,
        ArmExecutionMode::Thumb,
    );
}

#[test]
fn buffers_thumb_rom1_to_rom2_pop_program_counter_prefetch_overlap_until_program_counter_refill_flushes_it() {
    assert_buffered_non_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Thumb,
        0x0BFF_FFFC,
        0x0C00_0000,
        ArmExecutionMode::Thumb,
    );
}

#[test]
fn preserves_same_bank_condition_failed_arm_branch_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(SAME_BANK_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_arm_branch_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM0_TO_ROM1_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_arm_branch_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM1_TO_ROM2_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_arm_branch_with_link_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(SAME_BANK_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_arm_branch_with_link_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM0_TO_ROM1_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_arm_branch_with_link_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM1_TO_ROM2_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_arm_branch_exchange_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(SAME_BANK_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_arm_branch_exchange_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM0_TO_ROM1_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_arm_branch_exchange_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM1_TO_ROM2_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_arm_block_transfer_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(SAME_BANK_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_arm_block_transfer_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM0_TO_ROM1_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_arm_block_transfer_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM1_TO_ROM2_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_arm_program_counter_load_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(SAME_BANK_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_arm_program_counter_load_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM0_TO_ROM1_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_arm_program_counter_load_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM1_TO_ROM2_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_arm_status_restoring_program_counter_load_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(SAME_BANK_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_arm_status_restoring_program_counter_load_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM0_TO_ROM1_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_arm_status_restoring_program_counter_load_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM1_TO_ROM2_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_arm_program_counter_write_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(SAME_BANK_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_arm_program_counter_write_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM0_TO_ROM1_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_arm_program_counter_write_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM1_TO_ROM2_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_arm_status_restoring_program_counter_write_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(SAME_BANK_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_arm_status_restoring_program_counter_write_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM0_TO_ROM1_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_arm_status_restoring_program_counter_write_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM1_TO_ROM2_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_arm_exception_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(SAME_BANK_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_arm_exception_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM0_TO_ROM1_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_arm_exception_prefetch_credit_for_a_following_branch_exchange_to_thumb() {
    assert_condition_failed_arm_prefetch_carries_into_following_branch_exchange(ROM1_TO_ROM2_ARM_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_thumb_branch_prefetch_credit_for_the_following_fallthrough_fetches() {
    assert_condition_failed_thumb_prefetch_carries_into_fallthrough(SAME_BANK_THUMB_CONDITION_FAILED_FALLTHROUGH_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_thumb_branch_prefetch_credit_for_the_following_fallthrough_fetches() {
    assert_condition_failed_thumb_prefetch_carries_into_fallthrough(ROM0_TO_ROM1_THUMB_CONDITION_FAILED_FALLTHROUGH_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_thumb_branch_prefetch_credit_for_the_following_fallthrough_fetches() {
    assert_condition_failed_thumb_prefetch_carries_into_fallthrough(ROM1_TO_ROM2_THUMB_CONDITION_FAILED_FALLTHROUGH_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_thumb_branch_prefetch_credit_for_a_following_branch_with_link() {
    assert_condition_failed_thumb_prefetch_carries_into_following_branch_with_link(SAME_BANK_THUMB_CONDITION_FAILED_BRANCH_WITH_LINK_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_thumb_branch_prefetch_credit_for_a_following_branch_with_link() {
    assert_condition_failed_thumb_prefetch_carries_into_following_branch_with_link(ROM0_TO_ROM1_THUMB_CONDITION_FAILED_BRANCH_WITH_LINK_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_thumb_branch_prefetch_credit_for_a_following_branch_with_link() {
    assert_condition_failed_thumb_prefetch_carries_into_following_branch_with_link(ROM1_TO_ROM2_THUMB_CONDITION_FAILED_BRANCH_WITH_LINK_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_thumb_branch_prefetch_credit_for_a_following_branch_exchange_to_arm() {
    assert_condition_failed_thumb_prefetch_carries_into_following_branch_exchange(SAME_BANK_THUMB_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_thumb_branch_prefetch_credit_for_a_following_branch_exchange_to_arm() {
    assert_condition_failed_thumb_prefetch_carries_into_following_branch_exchange(ROM0_TO_ROM1_THUMB_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_thumb_branch_prefetch_credit_for_a_following_branch_exchange_to_arm() {
    assert_condition_failed_thumb_prefetch_carries_into_following_branch_exchange(ROM1_TO_ROM2_THUMB_CONDITION_FAILED_BRANCH_EXCHANGE_PREFETCH_PROFILE);
}

#[test]
fn preserves_same_bank_condition_failed_thumb_branch_prefetch_credit_for_a_following_high_register_move_program_counter_write() {
    assert_condition_failed_thumb_prefetch_carries_into_following_program_counter_write(
        SAME_BANK_THUMB_CONDITION_FAILED_PROGRAM_COUNTER_WRITE_PREFETCH_PROFILE,
    );
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_thumb_branch_prefetch_credit_for_a_following_high_register_move_program_counter_write() {
    assert_condition_failed_thumb_prefetch_carries_into_following_program_counter_write(
        ROM0_TO_ROM1_THUMB_CONDITION_FAILED_PROGRAM_COUNTER_WRITE_PREFETCH_PROFILE,
    );
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_thumb_branch_prefetch_credit_for_a_following_high_register_move_program_counter_write() {
    assert_condition_failed_thumb_prefetch_carries_into_following_program_counter_write(
        ROM1_TO_ROM2_THUMB_CONDITION_FAILED_PROGRAM_COUNTER_WRITE_PREFETCH_PROFILE,
    );
}

#[test]
fn preserves_same_bank_condition_failed_thumb_branch_prefetch_credit_for_a_following_pop_program_counter_load() {
    assert_condition_failed_thumb_prefetch_carries_into_following_program_counter_load(
        SAME_BANK_THUMB_CONDITION_FAILED_POP_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE,
    );
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_thumb_branch_prefetch_credit_for_a_following_pop_program_counter_load() {
    assert_condition_failed_thumb_prefetch_carries_into_following_program_counter_load(
        ROM0_TO_ROM1_THUMB_CONDITION_FAILED_POP_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE,
    );
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_thumb_branch_prefetch_credit_for_a_following_pop_program_counter_load() {
    assert_condition_failed_thumb_prefetch_carries_into_following_program_counter_load(
        ROM1_TO_ROM2_THUMB_CONDITION_FAILED_POP_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE,
    );
}

#[test]
fn preserves_same_bank_condition_failed_thumb_branch_prefetch_credit_for_a_following_empty_load_multiple_program_counter_load() {
    assert_condition_failed_thumb_prefetch_carries_into_following_program_counter_load(
        SAME_BANK_THUMB_CONDITION_FAILED_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE,
    );
}

#[test]
fn preserves_rom0_to_rom1_condition_failed_thumb_branch_prefetch_credit_for_a_following_empty_load_multiple_program_counter_load() {
    assert_condition_failed_thumb_prefetch_carries_into_following_program_counter_load(
        ROM0_TO_ROM1_THUMB_CONDITION_FAILED_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE,
    );
}

#[test]
fn preserves_rom1_to_rom2_condition_failed_thumb_branch_prefetch_credit_for_a_following_empty_load_multiple_program_counter_load() {
    assert_condition_failed_thumb_prefetch_carries_into_following_program_counter_load(
        ROM1_TO_ROM2_THUMB_CONDITION_FAILED_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_LOAD_PREFETCH_PROFILE,
    );
}

#[test]
fn buffers_arm_same_bank_status_restoring_load_multiple_prefetch_overlap_until_thumb_refill_flushes_it() {
    assert_buffered_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x0800_0000,
        LOAD_MULTIPLE_TRANSFER_WORD_COUNT as u8,
        0x0800_0020,
        ArmExecutionMode::Thumb,
    );
}

#[test]
fn buffers_arm_rom0_to_rom1_status_restoring_load_multiple_prefetch_overlap_until_thumb_refill_flushes_it() {
    assert_buffered_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x09FF_FFF8,
        LOAD_MULTIPLE_TRANSFER_WORD_COUNT as u8,
        0x0A00_0000,
        ArmExecutionMode::Thumb,
    );
}

#[test]
fn buffers_arm_rom1_to_rom2_status_restoring_load_multiple_prefetch_overlap_until_thumb_refill_flushes_it() {
    assert_buffered_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x0BFF_FFF8,
        LOAD_MULTIPLE_TRANSFER_WORD_COUNT as u8,
        0x0C00_0000,
        ArmExecutionMode::Thumb,
    );
}

#[test]
fn buffers_arm_same_bank_empty_status_restoring_load_multiple_prefetch_overlap_until_thumb_refill_flushes_it() {
    assert_buffered_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x0800_0000,
        0x0800_0020,
        ArmExecutionMode::Thumb,
    );
}

#[test]
fn buffers_arm_rom0_to_rom1_empty_status_restoring_load_multiple_prefetch_overlap_until_thumb_refill_flushes_it() {
    assert_buffered_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x09FF_FFF8,
        0x0A00_0000,
        ArmExecutionMode::Thumb,
    );
}

#[test]
fn buffers_arm_rom1_to_rom2_empty_status_restoring_load_multiple_prefetch_overlap_until_thumb_refill_flushes_it() {
    assert_buffered_empty_load_multiple_program_counter_control_transfer_prefetch_overlap(
        ArmExecutionMode::Arm,
        0x0BFF_FFF8,
        0x0C00_0000,
        ArmExecutionMode::Thumb,
    );
}
