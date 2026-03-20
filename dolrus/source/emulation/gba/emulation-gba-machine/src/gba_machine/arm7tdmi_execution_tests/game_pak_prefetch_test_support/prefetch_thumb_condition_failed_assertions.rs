use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation,
};
use super::prefetch_scenarios::RegisterExpectation;

const CONDITION_FAILED_BASELINE_WAITCNT: u16 = 0x0404;
const CONDITION_FAILED_PREFETCHED_WAITCNT: u16 = 0x4404;

const THUMB_CONDITION_FAILED_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
const THUMB_CONDITION_FAILED_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2505;
const THUMB_CONDITION_FAILED_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2606;

const SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
const THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
const THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };

#[derive(Clone, Copy)]
struct ThumbConditionFailedProfile {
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
enum ThumbConditionFailedSourcePreparation {
    ExecuteSourceStep,
    SeedAfterSourceStep,
}

const THUMB_CONDITION_FAILED_PROFILE: ThumbConditionFailedProfile = ThumbConditionFailedProfile {
    baseline_cycle_counts: [11, 3, 3, 3],
    prefetched_cycle_counts: [10, 1, 1, 1],
    source_instruction_address: 0x0800_0000,
    instruction_address: 0x0800_0002,
    first_fallthrough_instruction_address: 0x0800_0004,
    second_fallthrough_instruction_address: 0x0800_0006,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 3)),
    post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 2)),
    post_first_fallthrough_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0006, 1)),
};

const THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE: ThumbConditionFailedProfile = ThumbConditionFailedProfile {
    baseline_cycle_counts: [11, 3, 3, 5],
    prefetched_cycle_counts: [12, 1, 1, 1],
    source_instruction_address: 0x09FF_FFFA,
    instruction_address: 0x09FF_FFFC,
    first_fallthrough_instruction_address: 0x09FF_FFFE,
    second_fallthrough_instruction_address: 0x0A00_0000,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 3)),
    post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 2)),
    post_first_fallthrough_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 1)),
};

const THUMB_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE: ThumbConditionFailedProfile = ThumbConditionFailedProfile {
    baseline_cycle_counts: [12, 5, 5, 2],
    prefetched_cycle_counts: [14, 1, 1, 2],
    source_instruction_address: 0x0BFF_FFFA,
    instruction_address: 0x0BFF_FFFC,
    first_fallthrough_instruction_address: 0x0BFF_FFFE,
    second_fallthrough_instruction_address: 0x0C00_0000,
    post_source_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2)),
    post_condition_failed_prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 1)),
    post_first_fallthrough_prefetch_state: None,
};

pub(in super::super) fn assert_thumb_condition_failed_branch_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_thumb_condition_failed_branch_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        THUMB_CONDITION_FAILED_PROFILE,
        ThumbConditionFailedSourcePreparation::ExecuteSourceStep,
    );
}

pub(in super::super) fn assert_thumb_rom0_to_rom1_condition_failed_branch_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_thumb_condition_failed_branch_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        THUMB_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
        ThumbConditionFailedSourcePreparation::SeedAfterSourceStep,
    );
}

pub(in super::super) fn assert_thumb_rom1_to_rom2_condition_failed_branch_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_thumb_condition_failed_branch_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        THUMB_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
        ThumbConditionFailedSourcePreparation::SeedAfterSourceStep,
    );
}

fn assert_thumb_condition_failed_branch_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    profile: ThumbConditionFailedProfile,
    source_preparation: ThumbConditionFailedSourcePreparation,
) {
    assert_thumb_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    prepare_prefetched_thumb_condition_failed_source_state(&mut prefetched_machine, profile, source_preparation);

    assert_prefetched_thumb_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits, profile);
    assert_condition_failed_zero_flag_still_set(&prefetched_machine);

    assert_prefetched_thumb_condition_failed_fallthrough_steps(&mut prefetched_machine, profile);
}

fn assert_thumb_condition_failed_prefetch_cycle_counts(
    build_machine: fn(u16) -> GbaMachine,
    profile: ThumbConditionFailedProfile,
) {
    assert_prefetch_cycle_counts(
        build_machine,
        CONDITION_FAILED_BASELINE_WAITCNT,
        CONDITION_FAILED_PREFETCHED_WAITCNT,
        profile.baseline_cycle_counts,
        profile.prefetched_cycle_counts,
    );
}

fn prepare_prefetched_thumb_condition_failed_source_state(
    machine: &mut GbaMachine,
    profile: ThumbConditionFailedProfile,
    source_preparation: ThumbConditionFailedSourcePreparation,
) {
    match source_preparation {
        ThumbConditionFailedSourcePreparation::ExecuteSourceStep => assert_prefetched_thumb_condition_failed_source_step(machine, profile),
        ThumbConditionFailedSourcePreparation::SeedAfterSourceStep => {
            seed_prefetched_thumb_condition_failed_machine_after_source_step(machine, profile);
            assert_seeded_prefetched_thumb_condition_failed_source_state(machine, profile);
        }
    }
}

fn assert_prefetched_thumb_condition_failed_source_step(
    machine: &mut GbaMachine,
    profile: ThumbConditionFailedProfile,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        profile.source_instruction_address,
        THUMB_CONDITION_FAILED_SOURCE_OPCODE_BITS,
        profile.prefetched_cycle_counts[0],
    );
    assert_register_expectation(machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(machine, profile.post_source_prefetch_state);
}

fn seed_prefetched_thumb_condition_failed_machine_after_source_step(
    machine: &mut GbaMachine,
    profile: ThumbConditionFailedProfile,
) {
    machine.arm7tdmi_game_pak_prefetch_state = profile.post_source_prefetch_state;
    machine.arm7tdmi_next_instruction_fetch_is_sequential = true;
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            register_file.write_register(SOURCE_REGISTER_EXPECTATION.register_index, SOURCE_REGISTER_EXPECTATION.value)?;
            register_file.write_register(
                ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                profile.instruction_address.wrapping_add(
                    ArmExecutionMode::Thumb
                        .instruction_width_bytes()
                        .wrapping_mul(2),
                ),
            )
        })
        .unwrap();
}

fn assert_seeded_prefetched_thumb_condition_failed_source_state(
    machine: &GbaMachine,
    profile: ThumbConditionFailedProfile,
) {
    assert_register_expectation(machine, SOURCE_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(machine, profile.post_source_prefetch_state);
}

fn assert_prefetched_thumb_condition_failed_step(
    machine: &mut GbaMachine,
    condition_failed_opcode_bits: u32,
    profile: ThumbConditionFailedProfile,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        profile.instruction_address,
        condition_failed_opcode_bits,
        profile.prefetched_cycle_counts[1],
    );
    assert_game_pak_prefetch_state(machine, profile.post_condition_failed_prefetch_state);
}

fn assert_prefetched_thumb_condition_failed_fallthrough_steps(
    machine: &mut GbaMachine,
    profile: ThumbConditionFailedProfile,
) {
    assert_prefetched_thumb_condition_failed_first_fallthrough_step(machine, profile);
    assert_prefetched_thumb_condition_failed_second_fallthrough_step(machine, profile);
}

fn assert_prefetched_thumb_condition_failed_first_fallthrough_step(
    machine: &mut GbaMachine,
    profile: ThumbConditionFailedProfile,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        profile.first_fallthrough_instruction_address,
        THUMB_CONDITION_FAILED_FIRST_FALLTHROUGH_OPCODE_BITS,
        profile.prefetched_cycle_counts[2],
    );
    assert_register_expectation(machine, THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(machine, profile.post_first_fallthrough_prefetch_state);
}

fn assert_prefetched_thumb_condition_failed_second_fallthrough_step(
    machine: &mut GbaMachine,
    profile: ThumbConditionFailedProfile,
) {
    assert_next_instruction_step(
        machine,
        ArmExecutionMode::Thumb,
        profile.second_fallthrough_instruction_address,
        THUMB_CONDITION_FAILED_SECOND_FALLTHROUGH_OPCODE_BITS,
        profile.prefetched_cycle_counts[3],
    );
    assert_register_expectation(machine, THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION);
    assert_game_pak_prefetch_state(machine, None);
}

fn assert_condition_failed_zero_flag_still_set(machine: &GbaMachine) {
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );
}
