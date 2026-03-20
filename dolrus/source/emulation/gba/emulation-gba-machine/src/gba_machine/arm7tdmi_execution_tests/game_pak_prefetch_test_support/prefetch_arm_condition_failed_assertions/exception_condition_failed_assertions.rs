use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

use super::super::super::super::GbaMachine;
use super::super::prefetch_assertion_support::{
    assert_missing_saved_program_status_register, assert_program_status_register, assert_program_status_register_execution_mode,
    assert_program_status_register_privilege_mode, read_program_status_register,
};
use super::shared_arm_condition_failed_assertion_support::{
    ARM_CONDITION_FAILED_PROFILE, ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE, ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE, ArmConditionFailedProfile,
    ArmConditionFailedSourcePreparation, CONDITION_FAILED_PREFETCHED_WAITCNT, assert_arm_condition_failed_prefetch_cycle_counts,
    assert_prefetched_arm_condition_failed_fallthrough_steps, assert_prefetched_arm_condition_failed_step,
    prepare_prefetched_arm_condition_failed_source_state,
};

pub(in super::super::super) fn assert_arm_condition_failed_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_condition_failed_exception_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        ARM_CONDITION_FAILED_PROFILE,
        ArmConditionFailedSourcePreparation::ExecuteSourceStep,
    );
}

pub(in super::super::super) fn assert_arm_rom0_to_rom1_condition_failed_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_condition_failed_exception_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
        ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
    );
}

pub(in super::super::super) fn assert_arm_rom1_to_rom2_condition_failed_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_condition_failed_exception_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
        ArmConditionFailedSourcePreparation::SeedAfterSourceStep,
    );
}

fn assert_arm_condition_failed_exception_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    profile: ArmConditionFailedProfile,
    source_preparation: ArmConditionFailedSourcePreparation,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_privilege_mode(expected_program_status_register, ArmPrivilegeMode::System);
    assert!(expected_program_status_register.zero());
    assert!(expected_program_status_register.carry());

    prepare_prefetched_arm_condition_failed_source_state(&mut prefetched_machine, profile, source_preparation);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_missing_saved_program_status_register(&prefetched_machine);
    assert_eq!(
        prefetched_machine
            .arm7tdmi_register_file()
            .read_register(ARM_LINK_REGISTER_INDEX)
            .unwrap(),
        0
    );

    assert_prefetched_arm_condition_failed_fallthrough_steps(
        &mut prefetched_machine,
        profile,
        |_| {},
        |machine| {
            assert_program_status_register(machine, expected_program_status_register);
            assert_missing_saved_program_status_register(machine);
        },
    );
}
