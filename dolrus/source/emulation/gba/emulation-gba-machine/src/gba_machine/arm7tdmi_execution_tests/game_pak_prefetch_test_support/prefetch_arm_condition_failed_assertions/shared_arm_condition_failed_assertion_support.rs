use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{assert_game_pak_prefetch_state, assert_next_instruction_step, assert_register_expectation};
use super::super::prefetch_scenarios::RegisterExpectation;

pub(super) const CONDITION_FAILED_BASELINE_WAITCNT: u16 = 0x0404;
pub(super) const CONDITION_FAILED_PREFETCHED_WAITCNT: u16 = 0x4404;

const ARM_CONDITION_FAILED_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;

const SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};

#[derive(Clone, Copy)]
pub(super) struct ArmConditionFailedProfile {
    prefetched_source_cycle_count: u32,
    prefetched_condition_failed_cycle_count: u32,
    source_instruction_address: u32,
    instruction_address: u32,
    post_source_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    post_condition_failed_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
}

#[derive(Clone, Copy)]
pub(super) enum ArmConditionFailedSourcePreparation {
    ExecuteSourceStep,
    SeedAfterSourceStep,
}

pub(super) const ARM_CONDITION_FAILED_PROFILE: ArmConditionFailedProfile = ArmConditionFailedProfile {
    prefetched_source_cycle_count: 13,
    prefetched_condition_failed_cycle_count: 1,
    source_instruction_address: 0x0800_0000,
    instruction_address: 0x0800_0004,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 3)),
    post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0008, 1)),
};

pub(super) const ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE: ArmConditionFailedProfile = ArmConditionFailedProfile {
    prefetched_source_cycle_count: 13,
    prefetched_condition_failed_cycle_count: 1,
    source_instruction_address: 0x09FF_FFF4,
    instruction_address: 0x09FF_FFF8,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFF8, 3)),
    post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 1)),
};

pub(super) const ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE: ArmConditionFailedProfile = ArmConditionFailedProfile {
    prefetched_source_cycle_count: 19,
    prefetched_condition_failed_cycle_count: 1,
    source_instruction_address: 0x0BFF_FFF4,
    instruction_address: 0x0BFF_FFF8,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFF8, 2)),
    post_condition_failed_prefetch_state: None,
};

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
        profile.prefetched_condition_failed_cycle_count,
    );
    assert_game_pak_prefetch_state(machine, profile.post_condition_failed_prefetch_state);
}

pub(super) fn assert_condition_failed_zero_flag_still_set(machine: &GbaMachine) {
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );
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
        profile.prefetched_source_cycle_count,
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
