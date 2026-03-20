use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::super::GbaMachine;
use super::super::prefetch_assertion_support::{
    assert_missing_saved_program_status_register, assert_program_status_register, assert_register_expectations, read_program_status_register,
};
use super::super::prefetch_scenarios::RegisterExpectation;
use super::shared_arm_condition_failed_assertion_support::{
    ARM_CONDITION_FAILED_PROFILE, ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE, ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE, ArmConditionFailedProfile,
    ArmConditionFailedSourcePreparation, assert_arm_condition_failed_prefetch_cycle_counts, assert_condition_failed_zero_flag_still_set,
    assert_prefetched_arm_condition_failed_fallthrough_steps, assert_prefetched_arm_condition_failed_step,
    prepare_prefetched_arm_condition_failed_source_state,
};

const CONDITION_FAILED_BRANCH_OPCODE_BITS: u32 = 0x1A00_0005;
const CONDITION_FAILED_BRANCH_WITH_LINK_OPCODE_BITS: u32 = 0x1B00_0005;
const CONDITION_FAILED_BRANCH_EXCHANGE_OPCODE_BITS: u32 = 0x112F_FF13;

const SAME_BANK_BASE_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 2] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
];
const SAME_BANK_BRANCH_WITH_LINK_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: ARM_LINK_REGISTER_INDEX,
        value: 0x1234_5678,
    },
];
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
        value: 0x0800_0021,
    },
];

const ROM0_TO_ROM1_BASE_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 2] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
];
const ROM0_TO_ROM1_BRANCH_WITH_LINK_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: ARM_LINK_REGISTER_INDEX,
        value: 0x1234_5678,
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
        value: 0x0A00_0021,
    },
];

const ROM1_TO_ROM2_BASE_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 2] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
];
const ROM1_TO_ROM2_BRANCH_WITH_LINK_PRESERVED_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0200_0300,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0xCAFE_BABE,
    },
    RegisterExpectation {
        register_index: ARM_LINK_REGISTER_INDEX,
        value: 0x1234_5678,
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
        value: 0x0C00_0021,
    },
];

struct ArmConditionFailedBranchScenario {
    profile: ArmConditionFailedProfile,
    source_preparation: ArmConditionFailedSourcePreparation,
    condition_failed_opcode_bits: u32,
    preserved_register_expectations: &'static [RegisterExpectation],
}

pub(in super::super::super) fn assert_arm_condition_failed_branch_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_arm_condition_failed_branch_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedBranchScenario {
            profile: ARM_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::ExecuteSourceStep,
            condition_failed_opcode_bits: CONDITION_FAILED_BRANCH_OPCODE_BITS,
            preserved_register_expectations: &SAME_BANK_BASE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_branch_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_arm_condition_failed_branch_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedBranchScenario {
            profile: ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
            condition_failed_opcode_bits: CONDITION_FAILED_BRANCH_OPCODE_BITS,
            preserved_register_expectations: &ROM0_TO_ROM1_BASE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_branch_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_arm_condition_failed_branch_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedBranchScenario {
            profile: ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
            condition_failed_opcode_bits: CONDITION_FAILED_BRANCH_OPCODE_BITS,
            preserved_register_expectations: &ROM1_TO_ROM2_BASE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_arm_condition_failed_branch_with_link_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_arm_condition_failed_branch_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedBranchScenario {
            profile: ARM_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::ExecuteSourceStep,
            condition_failed_opcode_bits: CONDITION_FAILED_BRANCH_WITH_LINK_OPCODE_BITS,
            preserved_register_expectations: &SAME_BANK_BRANCH_WITH_LINK_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_branch_with_link_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_arm_condition_failed_branch_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedBranchScenario {
            profile: ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
            condition_failed_opcode_bits: CONDITION_FAILED_BRANCH_WITH_LINK_OPCODE_BITS,
            preserved_register_expectations: &ROM0_TO_ROM1_BRANCH_WITH_LINK_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_branch_with_link_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_arm_condition_failed_branch_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedBranchScenario {
            profile: ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
            condition_failed_opcode_bits: CONDITION_FAILED_BRANCH_WITH_LINK_OPCODE_BITS,
            preserved_register_expectations: &ROM1_TO_ROM2_BRANCH_WITH_LINK_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_arm_condition_failed_branch_exchange_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_arm_condition_failed_branch_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedBranchScenario {
            profile: ARM_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::ExecuteSourceStep,
            condition_failed_opcode_bits: CONDITION_FAILED_BRANCH_EXCHANGE_OPCODE_BITS,
            preserved_register_expectations: &SAME_BANK_BRANCH_EXCHANGE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_branch_exchange_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_arm_condition_failed_branch_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedBranchScenario {
            profile: ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
            condition_failed_opcode_bits: CONDITION_FAILED_BRANCH_EXCHANGE_OPCODE_BITS,
            preserved_register_expectations: &ROM0_TO_ROM1_BRANCH_EXCHANGE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_branch_exchange_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_arm_condition_failed_branch_prefetch_behavior_for_scenario(
        build_machine,
        ArmConditionFailedBranchScenario {
            profile: ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
            source_preparation: ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
            condition_failed_opcode_bits: CONDITION_FAILED_BRANCH_EXCHANGE_OPCODE_BITS,
            preserved_register_expectations: &ROM1_TO_ROM2_BRANCH_EXCHANGE_PRESERVED_REGISTER_EXPECTATIONS,
        },
    );
}

fn assert_arm_condition_failed_branch_prefetch_behavior_for_scenario(
    build_machine: fn(u16) -> GbaMachine,
    scenario: ArmConditionFailedBranchScenario,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, scenario.profile);

    let mut prefetched_machine = build_machine(super::shared_arm_condition_failed_assertion_support::CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);

    prepare_prefetched_arm_condition_failed_source_state(&mut prefetched_machine, scenario.profile, scenario.source_preparation);
    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, scenario.condition_failed_opcode_bits, scenario.profile);
    assert_condition_failed_zero_flag_still_set(&prefetched_machine);
    assert_register_expectations(&prefetched_machine, scenario.preserved_register_expectations);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_missing_saved_program_status_register(&prefetched_machine);

    assert_prefetched_arm_condition_failed_fallthrough_steps(
        &mut prefetched_machine,
        scenario.profile,
        |machine| {
            assert_register_expectations(machine, scenario.preserved_register_expectations);
            assert_program_status_register(machine, expected_program_status_register);
            assert_missing_saved_program_status_register(machine);
            assert_eq!(
                machine
                    .arm7tdmi_register_file()
                    .program_status_register()
                    .execution_mode(),
                ArmExecutionMode::Arm
            );
        },
        |machine| {
            assert_register_expectations(machine, scenario.preserved_register_expectations);
            assert_program_status_register(machine, expected_program_status_register);
            assert_missing_saved_program_status_register(machine);
            assert_eq!(
                machine
                    .arm7tdmi_register_file()
                    .program_status_register()
                    .execution_mode(),
                ArmExecutionMode::Arm
            );
        },
    );
}
