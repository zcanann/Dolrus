use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_program_status_register, assert_register_expectations,
    expected_post_refill_program_counter, read_program_status_register,
};
use super::super::prefetch_scenarios::RegisterExpectation;
use super::shared_thumb_condition_failed_assertion_support::{
    CONDITION_FAILED_BASELINE_WAITCNT, CONDITION_FAILED_PREFETCHED_WAITCNT, THUMB_CONDITION_FAILED_PROFILE, THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
    THUMB_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE, ThumbConditionFailedProfile, ThumbConditionFailedSourcePreparation,
    assert_condition_failed_zero_flag_still_set, assert_prefetched_thumb_condition_failed_step, prepare_prefetched_thumb_condition_failed_source_state,
};

const CONDITION_FAILED_BRANCH_OPCODE_BITS: u32 = 0x0000_D10D;
const BRANCH_EXCHANGE_OPCODE_BITS: u32 = 0x0000_4718;
const TARGET_OPCODE_BITS: u32 = 0xE3A0_4004;

const SAME_BANK_BRANCH_EXCHANGE_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0800_0020,
    },
];
const ROM0_TO_ROM1_BRANCH_EXCHANGE_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0A00_0020,
    },
];
const ROM1_TO_ROM2_BRANCH_EXCHANGE_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x0C00_0020,
    },
];
const TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };

struct ThumbConditionFailedBranchExchangeScenario {
    profile: ThumbConditionFailedProfile,
    source_preparation: ThumbConditionFailedSourcePreparation,
    baseline_cycle_counts: [u32; 4],
    prefetched_cycle_counts: [u32; 4],
    branch_exchange_instruction_address: u32,
    target_instruction_address: u32,
    preserved_register_expectations: &'static [RegisterExpectation],
}

pub(in super::super::super) fn assert_thumb_condition_failed_branch_exchange_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_thumb_condition_failed_branch_exchange_prefetch_behavior_for_scenario(
        build_machine,
        ThumbConditionFailedBranchExchangeScenario {
            profile: THUMB_CONDITION_FAILED_PROFILE,
            source_preparation: ThumbConditionFailedSourcePreparation::ExecuteSourceStep,
            baseline_cycle_counts: [11, 3, 16, 6],
            prefetched_cycle_counts: [10, 1, 14, 6],
            branch_exchange_instruction_address: 0x0800_0004,
            target_instruction_address: 0x0800_0020,
            preserved_register_expectations: &SAME_BANK_BRANCH_EXCHANGE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_thumb_rom0_to_rom1_condition_failed_branch_exchange_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_thumb_condition_failed_branch_exchange_prefetch_behavior_for_scenario(
        build_machine,
        ThumbConditionFailedBranchExchangeScenario {
            profile: THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
            source_preparation: ThumbConditionFailedSourcePreparation::SeedAfterSourceStep,
            baseline_cycle_counts: [11, 3, 23, 10],
            prefetched_cycle_counts: [12, 1, 21, 10],
            branch_exchange_instruction_address: 0x09FF_FFFE,
            target_instruction_address: 0x0A00_0020,
            preserved_register_expectations: &ROM0_TO_ROM1_BRANCH_EXCHANGE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_condition_failed_branch_exchange_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_thumb_condition_failed_branch_exchange_prefetch_behavior_for_scenario(
        build_machine,
        ThumbConditionFailedBranchExchangeScenario {
            profile: THUMB_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
            source_preparation: ThumbConditionFailedSourcePreparation::SeedAfterSourceStep,
            baseline_cycle_counts: [12, 5, 16, 4],
            prefetched_cycle_counts: [14, 1, 12, 4],
            branch_exchange_instruction_address: 0x0BFF_FFFE,
            target_instruction_address: 0x0C00_0020,
            preserved_register_expectations: &ROM1_TO_ROM2_BRANCH_EXCHANGE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

fn assert_thumb_condition_failed_branch_exchange_prefetch_behavior_for_scenario(
    build_machine: fn(u16) -> GbaMachine,
    scenario: ThumbConditionFailedBranchExchangeScenario,
) {
    assert_prefetch_cycle_counts(
        build_machine,
        CONDITION_FAILED_BASELINE_WAITCNT,
        CONDITION_FAILED_PREFETCHED_WAITCNT,
        scenario.baseline_cycle_counts,
        scenario.prefetched_cycle_counts,
    );

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let mut expected_post_branch_exchange_program_status_register = expected_program_status_register;
    expected_post_branch_exchange_program_status_register.set_execution_mode(ArmExecutionMode::Arm);

    prepare_prefetched_thumb_condition_failed_source_state(&mut prefetched_machine, scenario.profile, scenario.source_preparation);
    assert_prefetched_thumb_condition_failed_step(&mut prefetched_machine, CONDITION_FAILED_BRANCH_OPCODE_BITS, scenario.profile);
    assert_condition_failed_zero_flag_still_set(&prefetched_machine);
    assert_register_expectations(&prefetched_machine, scenario.preserved_register_expectations);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        scenario.branch_exchange_instruction_address,
        BRANCH_EXCHANGE_OPCODE_BITS,
        scenario.prefetched_cycle_counts[2],
    );
    assert_register_expectations(&prefetched_machine, scenario.preserved_register_expectations);
    assert_program_status_register(&prefetched_machine, expected_post_branch_exchange_program_status_register);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        expected_post_refill_program_counter(ArmExecutionMode::Arm, scenario.target_instruction_address)
    );
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        scenario.target_instruction_address,
        TARGET_OPCODE_BITS,
        scenario.prefetched_cycle_counts[3],
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(TARGET_REGISTER_EXPECTATION.register_index)
            .unwrap(),
        TARGET_REGISTER_EXPECTATION.value
    );
    assert_program_status_register(&prefetched_machine, expected_post_branch_exchange_program_status_register);
}
