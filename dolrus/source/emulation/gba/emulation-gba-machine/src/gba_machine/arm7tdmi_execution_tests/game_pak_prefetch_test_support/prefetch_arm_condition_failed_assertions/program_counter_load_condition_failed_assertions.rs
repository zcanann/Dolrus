use super::super::super::super::GbaMachine;
use super::super::prefetch_scenarios::RegisterExpectation;
use super::shared_arm_condition_failed_assertion_support::{
    ARM_CONDITION_FAILED_PROFILE, ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE, ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE, ArmConditionFailedProfile,
    ArmConditionFailedSourcePreparation, CONDITION_FAILED_PREFETCHED_WAITCNT, assert_arm_condition_failed_prefetch_cycle_counts,
    assert_condition_failed_zero_flag_still_set, assert_optional_register_expectation, assert_prefetched_arm_condition_failed_fallthrough_steps,
    assert_prefetched_arm_condition_failed_step, prepare_prefetched_arm_condition_failed_source_state,
};

pub(in super::super::super) fn assert_arm_condition_failed_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        post_condition_failed_register_expectation,
        ARM_CONDITION_FAILED_PROFILE,
        ArmConditionFailedSourcePreparation::ExecuteSourceStep,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        post_condition_failed_register_expectation,
        ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
        ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        post_condition_failed_register_expectation,
        ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
        ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
    );
}

fn assert_arm_condition_failed_program_counter_load_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
    profile: ArmConditionFailedProfile,
    source_preparation: ArmConditionFailedSourcePreparation,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    prepare_prefetched_arm_condition_failed_source_state(&mut prefetched_machine, profile, source_preparation);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits, profile);
    assert_condition_failed_zero_flag_still_set(&prefetched_machine);
    assert_optional_register_expectation(&prefetched_machine, post_condition_failed_register_expectation);

    assert_prefetched_arm_condition_failed_fallthrough_steps(
        &mut prefetched_machine,
        profile,
        |_| {},
        |machine| assert_optional_register_expectation(machine, post_condition_failed_register_expectation),
    );
}
