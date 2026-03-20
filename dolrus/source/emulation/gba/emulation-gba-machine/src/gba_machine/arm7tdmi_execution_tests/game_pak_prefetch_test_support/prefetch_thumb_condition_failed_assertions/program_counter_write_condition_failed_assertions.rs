use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectations,
    expected_post_refill_program_counter, read_program_status_register,
};
use super::super::prefetch_scenarios::RegisterExpectation;
use super::shared_thumb_condition_failed_assertion_support::{
    CONDITION_FAILED_BASELINE_WAITCNT, CONDITION_FAILED_PREFETCHED_WAITCNT, THUMB_CONDITION_FAILED_PROFILE, THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
    THUMB_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE, ThumbConditionFailedProfile, ThumbConditionFailedSourcePreparation,
    assert_condition_failed_zero_flag_still_set, assert_prefetched_thumb_condition_failed_step, prepare_prefetched_thumb_condition_failed_source_state,
};

const CONDITION_FAILED_BRANCH_OPCODE_BITS: u32 = 0x0000_D10D;
const HIGH_REGISTER_MOVE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0x0000_46C7;
const TARGET_OPCODE_BITS: u32 = 0x0000_2606;

const SAME_BANK_PROGRAM_COUNTER_WRITE_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: 8,
        value: 0x0800_0021,
    },
];
const ROM0_TO_ROM1_PROGRAM_COUNTER_WRITE_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: 8,
        value: 0x0A00_0021,
    },
];
const ROM1_TO_ROM2_PROGRAM_COUNTER_WRITE_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: 8,
        value: 0x0C00_0021,
    },
];
const TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };

struct ThumbConditionFailedProgramCounterWriteScenario {
    profile: ThumbConditionFailedProfile,
    source_preparation: ThumbConditionFailedSourcePreparation,
    baseline_cycle_counts: [u32; 4],
    prefetched_cycle_counts: [u32; 4],
    program_counter_write_instruction_address: u32,
    target_instruction_address: u32,
    preserved_register_expectations: &'static [RegisterExpectation],
}

pub(in super::super::super) fn assert_thumb_condition_failed_high_register_move_program_counter_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_thumb_condition_failed_program_counter_write_prefetch_behavior_for_scenario(
        build_machine,
        ThumbConditionFailedProgramCounterWriteScenario {
            profile: THUMB_CONDITION_FAILED_PROFILE,
            source_preparation: ThumbConditionFailedSourcePreparation::ExecuteSourceStep,
            baseline_cycle_counts: [11, 3, 10, 3],
            prefetched_cycle_counts: [10, 1, 8, 3],
            program_counter_write_instruction_address: 0x0800_0004,
            target_instruction_address: 0x0800_0020,
            preserved_register_expectations: &SAME_BANK_PROGRAM_COUNTER_WRITE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_thumb_rom0_to_rom1_condition_failed_high_register_move_program_counter_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_thumb_condition_failed_program_counter_write_prefetch_behavior_for_scenario(
        build_machine,
        ThumbConditionFailedProgramCounterWriteScenario {
            profile: THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
            source_preparation: ThumbConditionFailedSourcePreparation::SeedAfterSourceStep,
            baseline_cycle_counts: [11, 3, 13, 5],
            prefetched_cycle_counts: [12, 1, 11, 5],
            program_counter_write_instruction_address: 0x09FF_FFFE,
            target_instruction_address: 0x0A00_0020,
            preserved_register_expectations: &ROM0_TO_ROM1_PROGRAM_COUNTER_WRITE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_thumb_rom1_to_rom2_condition_failed_high_register_move_program_counter_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine
) {
    assert_thumb_condition_failed_program_counter_write_prefetch_behavior_for_scenario(
        build_machine,
        ThumbConditionFailedProgramCounterWriteScenario {
            profile: THUMB_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
            source_preparation: ThumbConditionFailedSourcePreparation::SeedAfterSourceStep,
            baseline_cycle_counts: [12, 5, 12, 2],
            prefetched_cycle_counts: [14, 1, 8, 2],
            program_counter_write_instruction_address: 0x0BFF_FFFE,
            target_instruction_address: 0x0C00_0020,
            preserved_register_expectations: &ROM1_TO_ROM2_PROGRAM_COUNTER_WRITE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

fn assert_thumb_condition_failed_program_counter_write_prefetch_behavior_for_scenario(
    build_machine: fn(u16) -> GbaMachine,
    scenario: ThumbConditionFailedProgramCounterWriteScenario,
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

    prepare_prefetched_thumb_condition_failed_source_state(&mut prefetched_machine, scenario.profile, scenario.source_preparation);
    assert_prefetched_thumb_condition_failed_step(&mut prefetched_machine, CONDITION_FAILED_BRANCH_OPCODE_BITS, scenario.profile);
    assert_condition_failed_zero_flag_still_set(&prefetched_machine);
    assert_register_expectations(&prefetched_machine, scenario.preserved_register_expectations);
    assert_eq!(read_program_status_register(&prefetched_machine), expected_program_status_register);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        scenario.program_counter_write_instruction_address,
        HIGH_REGISTER_MOVE_PROGRAM_COUNTER_OPCODE_BITS,
        scenario.prefetched_cycle_counts[2],
    );
    assert_register_expectations(&prefetched_machine, scenario.preserved_register_expectations);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(15)
            .unwrap(),
        expected_post_refill_program_counter(ArmExecutionMode::Thumb, scenario.target_instruction_address)
    );
    assert_game_pak_prefetch_state(&prefetched_machine, None);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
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
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .program_status_register()
            .execution_mode(),
        ArmExecutionMode::Thumb
    );
}
