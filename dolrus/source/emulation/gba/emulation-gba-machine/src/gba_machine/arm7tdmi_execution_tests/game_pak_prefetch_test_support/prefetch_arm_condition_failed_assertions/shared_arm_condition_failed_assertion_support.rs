use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation,
};
use super::super::prefetch_scenarios::RegisterExpectation;

pub(super) const CONDITION_FAILED_BASELINE_WAITCNT: u16 = 0x0404;
pub(super) const CONDITION_FAILED_PREFETCHED_WAITCNT: u16 = 0x4404;

const ARM_CONDITION_FAILED_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
const ARM_CONDITION_FAILED_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_4004;
const ARM_CONDITION_FAILED_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_5005;

const SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
const ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };

#[derive(Clone, Copy)]
pub(super) struct ArmConditionFailedProfile {
    baseline_cycle_counts: [u32; 4],
    prefetched_cycle_counts: [u32; 4],
    source_instruction_address: u32,
    instruction_address: u32,
    first_fallthrough_instruction_address: u32,
    second_fallthrough_instruction_address: u32,
    post_source_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    post_condition_failed_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    post_first_fallthrough_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
}

#[derive(Clone, Copy)]
pub(super) enum ArmConditionFailedSourcePreparation {
    ExecuteSourceStep,
    SeedAfterSourceStep,
}

pub(super) const ARM_CONDITION_FAILED_PROFILE: ArmConditionFailedProfile = ArmConditionFailedProfile {
    baseline_cycle_counts: [14, 6, 6, 6],
    prefetched_cycle_counts: [13, 1, 3, 6],
    source_instruction_address: 0x0800_0000,
    instruction_address: 0x0800_0004,
    first_fallthrough_instruction_address: 0x0800_0008,
    second_fallthrough_instruction_address: 0x0800_000C,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 3)),
    post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 1)),
    post_first_fallthrough_prefetch_state: None,
};

pub(super) const ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE: ArmConditionFailedProfile = ArmConditionFailedProfile {
    baseline_cycle_counts: [14, 6, 6, 10],
    prefetched_cycle_counts: [13, 1, 3, 10],
    source_instruction_address: 0x09FF_FFF4,
    instruction_address: 0x09FF_FFF8,
    first_fallthrough_instruction_address: 0x09FF_FFFC,
    second_fallthrough_instruction_address: 0x0A00_0000,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFF8, 3)),
    post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 1)),
    post_first_fallthrough_prefetch_state: None,
};

pub(super) const ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE: ArmConditionFailedProfile = ArmConditionFailedProfile {
    baseline_cycle_counts: [17, 10, 10, 4],
    prefetched_cycle_counts: [19, 1, 10, 4],
    source_instruction_address: 0x0BFF_FFF4,
    instruction_address: 0x0BFF_FFF8,
    first_fallthrough_instruction_address: 0x0BFF_FFFC,
    second_fallthrough_instruction_address: 0x0C00_0000,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFF8, 2)),
    post_condition_failed_prefetch_state: None,
    post_first_fallthrough_prefetch_state: None,
};

pub(super) fn assert_arm_condition_failed_prefetch_cycle_counts(
    build_machine: fn(u16) -> GbaMachine,
    profile: ArmConditionFailedProfile,
) {
    assert_prefetch_cycle_counts(
        build_machine,
        CONDITION_FAILED_BASELINE_WAITCNT,
        CONDITION_FAILED_PREFETCHED_WAITCNT,
        profile.baseline_cycle_counts,
        profile.prefetched_cycle_counts,
    );
}

pub(super) fn prepare_prefetched_arm_condition_failed_source_state(
    machine: &mut GbaMachine,
    profile: ArmConditionFailedProfile,
    source_preparation: ArmConditionFailedSourcePreparation,
) {
    match source_preparation {
        ArmConditionFailedSourcePreparation::ExecuteSourceStep => assert_prefetched_arm_condition_failed_source_step(machine, profile),
        ArmConditionFailedSourcePreparation::SeedAfterSourceStep => {
            seed_prefetched_arm_condition_failed_machine_after_source_step(machine, profile);
            assert_seeded_prefetched_arm_condition_failed_source_state(machine, profile);
        }
    }
}

pub(super) fn assert_prefetched_arm_condition_failed_step(
    machine: &mut GbaMachine,
    condition_failed_opcode_bits: u32,
    profile: ArmConditionFailedProfile,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        profile.instruction_address,
        condition_failed_opcode_bits,
        profile.prefetched_cycle_counts[1],
    );
    assert_game_pak_prefetch_state(machine, profile.post_condition_failed_prefetch_state);
}

pub(super) fn assert_prefetched_arm_condition_failed_fallthrough_steps<AfterFirstStep, AfterSecondStep>(
    machine: &mut GbaMachine,
    profile: ArmConditionFailedProfile,
    after_first_step: AfterFirstStep,
    after_second_step: AfterSecondStep,
) where
    AfterFirstStep: FnOnce(&GbaMachine),
    AfterSecondStep: FnOnce(&GbaMachine),
{
    assert_prefetched_arm_condition_failed_first_fallthrough_step(machine, profile);
    after_first_step(machine);

    assert_prefetched_arm_condition_failed_second_fallthrough_step(machine, profile);
    after_second_step(machine);
}

pub(super) fn assert_condition_failed_zero_flag_still_set(machine: &GbaMachine) {
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );
}

pub(super) fn assert_optional_register_expectation(
    machine: &GbaMachine,
    register_expectation: Option<RegisterExpectation>,
) {
    if let Some(register_expectation) = register_expectation {
        assert_register_expectation(machine, register_expectation);
    }
}

fn assert_prefetched_arm_condition_failed_source_step(
    machine: &mut GbaMachine,
    profile: ArmConditionFailedProfile,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        profile.source_instruction_address,
        ARM_CONDITION_FAILED_SOURCE_OPCODE_BITS,
        profile.prefetched_cycle_counts[0],
    );
    assert_register_expectation(machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(machine, profile.post_source_prefetch_state);
}

fn seed_prefetched_arm_condition_failed_machine_after_source_step(
    machine: &mut GbaMachine,
    profile: ArmConditionFailedProfile,
) {
    machine.arm7tdmi_game_pak_prefetch_state = profile.post_source_prefetch_state;
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(SOURCE_REGISTER_EXPECTATION.register_index, SOURCE_REGISTER_EXPECTATION.value)?;
            register_file.write_register(
                ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                profile
                    .instruction_address
                    .wrapping_add(ArmExecutionMode::Arm.instruction_width_bytes().wrapping_mul(2)),
            )
        })
        .unwrap();
}

fn assert_seeded_prefetched_arm_condition_failed_source_state(
    machine: &GbaMachine,
    profile: ArmConditionFailedProfile,
) {
    assert_register_expectation(machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(machine, profile.post_source_prefetch_state);
}

fn assert_prefetched_arm_condition_failed_first_fallthrough_step(
    machine: &mut GbaMachine,
    profile: ArmConditionFailedProfile,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        profile.first_fallthrough_instruction_address,
        ARM_CONDITION_FAILED_FIRST_FALLTHROUGH_OPCODE_BITS,
        profile.prefetched_cycle_counts[2],
    );
    assert_register_expectation(machine, ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(machine, profile.post_first_fallthrough_prefetch_state);
}

fn assert_prefetched_arm_condition_failed_second_fallthrough_step(
    machine: &mut GbaMachine,
    profile: ArmConditionFailedProfile,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Arm,
        profile.second_fallthrough_instruction_address,
        ARM_CONDITION_FAILED_SECOND_FALLTHROUGH_OPCODE_BITS,
        profile.prefetched_cycle_counts[3],
    );
    assert_register_expectation(machine, ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(machine, None);
}
