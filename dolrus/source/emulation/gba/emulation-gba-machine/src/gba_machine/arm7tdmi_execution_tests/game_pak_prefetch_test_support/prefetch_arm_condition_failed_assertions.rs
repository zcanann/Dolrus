use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

use super::super::super::GbaMachine;
use super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_missing_saved_program_status_register, assert_next_instruction_step, assert_prefetch_cycle_counts,
    assert_program_status_register, assert_program_status_register_execution_mode, assert_program_status_register_privilege_mode, assert_register_expectation,
    assert_register_expectations, assert_saved_program_status_register, read_program_status_register, read_saved_program_status_register,
};
use super::prefetch_scenarios::RegisterExpectation;

const CONDITION_FAILED_BASELINE_WAITCNT: u16 = 0x0404;
const CONDITION_FAILED_PREFETCHED_WAITCNT: u16 = 0x4404;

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
struct ArmConditionFailedProfile {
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

const ARM_CONDITION_FAILED_PROFILE: ArmConditionFailedProfile = ArmConditionFailedProfile {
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

const ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE: ArmConditionFailedProfile = ArmConditionFailedProfile {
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

const ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE: ArmConditionFailedProfile = ArmConditionFailedProfile {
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

pub(in super::super) fn assert_arm_condition_failed_program_counter_write_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    preserved_register_expectations: &[RegisterExpectation],
) {
    assert_arm_condition_failed_program_counter_write_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        preserved_register_expectations,
        ARM_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_condition_failed_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_condition_failed_program_counter_load_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        post_condition_failed_register_expectation,
        ARM_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_rom0_to_rom1_condition_failed_program_counter_write_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    preserved_register_expectations: &[RegisterExpectation],
) {
    assert_arm_rom_boundary_condition_failed_program_counter_write_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        preserved_register_expectations,
        ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_rom0_to_rom1_condition_failed_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_rom_boundary_condition_failed_program_counter_load_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        post_condition_failed_register_expectation,
        ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_rom1_to_rom2_condition_failed_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_rom_boundary_condition_failed_program_counter_load_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        post_condition_failed_register_expectation,
        ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_rom1_to_rom2_condition_failed_program_counter_write_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    preserved_register_expectations: &[RegisterExpectation],
) {
    assert_arm_rom_boundary_condition_failed_program_counter_write_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        preserved_register_expectations,
        ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        ARM_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_rom_boundary_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_rom_boundary_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        post_condition_failed_register_expectation,
        ARM_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_rom0_to_rom1_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_rom_boundary_condition_failed_status_restoring_program_counter_load_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        post_condition_failed_register_expectation,
        ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_rom1_to_rom2_condition_failed_status_restoring_program_counter_load_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
) {
    assert_arm_rom_boundary_condition_failed_status_restoring_program_counter_load_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        post_condition_failed_register_expectation,
        ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_condition_failed_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_condition_failed_exception_prefetch_behavior_for_profile(build_machine, condition_failed_opcode_bits, ARM_CONDITION_FAILED_PROFILE);
}

pub(in super::super) fn assert_arm_rom0_to_rom1_condition_failed_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_rom_boundary_condition_failed_exception_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        ARM_ROM0_TO_ROM1_CONDITION_FAILED_PROFILE,
    );
}

pub(in super::super) fn assert_arm_rom1_to_rom2_condition_failed_exception_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
) {
    assert_arm_rom_boundary_condition_failed_exception_prefetch_behavior_for_profile(
        build_machine,
        condition_failed_opcode_bits,
        ARM_ROM1_TO_ROM2_CONDITION_FAILED_PROFILE,
    );
}

fn assert_arm_condition_failed_program_counter_write_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    preserved_register_expectations: &[RegisterExpectation],
    profile: ArmConditionFailedProfile,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);

    assert_prefetched_arm_condition_failed_source_step(&mut prefetched_machine, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

    assert_prefetched_arm_condition_failed_fallthrough_steps(
        &mut prefetched_machine,
        profile,
        |machine| {
            assert_program_status_register(machine, expected_program_status_register);
            assert_register_expectations(machine, preserved_register_expectations);
        },
        |machine| {
            assert_program_status_register(machine, expected_program_status_register);
            assert_register_expectations(machine, preserved_register_expectations);
        },
    );
}

fn assert_arm_rom_boundary_condition_failed_program_counter_write_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    preserved_register_expectations: &[RegisterExpectation],
    profile: ArmConditionFailedProfile,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);

    seed_prefetched_arm_condition_failed_machine_after_source_step(&mut prefetched_machine, profile);
    assert_seeded_prefetched_arm_condition_failed_source_state(&prefetched_machine, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_register_expectations(&prefetched_machine, preserved_register_expectations);

    assert_prefetched_arm_condition_failed_fallthrough_steps(
        &mut prefetched_machine,
        profile,
        |machine| {
            assert_program_status_register(machine, expected_program_status_register);
            assert_register_expectations(machine, preserved_register_expectations);
        },
        |machine| {
            assert_program_status_register(machine, expected_program_status_register);
            assert_register_expectations(machine, preserved_register_expectations);
        },
    );
}

fn assert_arm_condition_failed_program_counter_load_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
    profile: ArmConditionFailedProfile,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);

    assert_prefetched_arm_condition_failed_source_step(&mut prefetched_machine, profile);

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

fn assert_arm_rom_boundary_condition_failed_program_counter_load_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
    profile: ArmConditionFailedProfile,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    seed_prefetched_arm_condition_failed_machine_after_source_step(&mut prefetched_machine, profile);
    assert_seeded_prefetched_arm_condition_failed_source_state(&prefetched_machine, profile);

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

fn assert_arm_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    profile: ArmConditionFailedProfile,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let expected_saved_program_status_register = read_saved_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_execution_mode(expected_saved_program_status_register, ArmExecutionMode::Thumb);

    assert_prefetched_arm_condition_failed_source_step(&mut prefetched_machine, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);

    assert_prefetched_arm_condition_failed_fallthrough_steps(
        &mut prefetched_machine,
        profile,
        |machine| assert_program_status_register(machine, expected_program_status_register),
        |machine| {
            assert_program_status_register(machine, expected_program_status_register);
            assert_saved_program_status_register(machine, expected_saved_program_status_register);
        },
    );
}

fn assert_arm_rom_boundary_condition_failed_status_restoring_program_counter_data_processing_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    profile: ArmConditionFailedProfile,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let expected_saved_program_status_register = read_saved_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_execution_mode(expected_saved_program_status_register, ArmExecutionMode::Thumb);

    seed_prefetched_arm_condition_failed_machine_after_source_step(&mut prefetched_machine, profile);
    assert_seeded_prefetched_arm_condition_failed_source_state(&prefetched_machine, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);

    assert_prefetched_arm_condition_failed_fallthrough_steps(
        &mut prefetched_machine,
        profile,
        |machine| assert_program_status_register(machine, expected_program_status_register),
        |machine| {
            assert_program_status_register(machine, expected_program_status_register);
            assert_saved_program_status_register(machine, expected_saved_program_status_register);
        },
    );
}

fn assert_arm_condition_failed_status_restoring_program_counter_load_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
    profile: ArmConditionFailedProfile,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let expected_saved_program_status_register = read_saved_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_execution_mode(expected_saved_program_status_register, ArmExecutionMode::Thumb);

    assert_prefetched_arm_condition_failed_source_step(&mut prefetched_machine, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);
    assert_optional_register_expectation(&prefetched_machine, post_condition_failed_register_expectation);

    assert_prefetched_arm_condition_failed_fallthrough_steps(
        &mut prefetched_machine,
        profile,
        |machine| assert_program_status_register(machine, expected_program_status_register),
        |machine| {
            assert_program_status_register(machine, expected_program_status_register);
            assert_saved_program_status_register(machine, expected_saved_program_status_register);
            assert_optional_register_expectation(machine, post_condition_failed_register_expectation);
        },
    );
}

fn assert_arm_rom_boundary_condition_failed_status_restoring_program_counter_load_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    post_condition_failed_register_expectation: Option<RegisterExpectation>,
    profile: ArmConditionFailedProfile,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);
    let expected_saved_program_status_register = read_saved_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_execution_mode(expected_saved_program_status_register, ArmExecutionMode::Thumb);

    seed_prefetched_arm_condition_failed_machine_after_source_step(&mut prefetched_machine, profile);
    assert_seeded_prefetched_arm_condition_failed_source_state(&prefetched_machine, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);

    assert_prefetched_arm_condition_failed_step(&mut prefetched_machine, condition_failed_opcode_bits, profile);
    assert_program_status_register(&prefetched_machine, expected_program_status_register);
    assert_saved_program_status_register(&prefetched_machine, expected_saved_program_status_register);
    assert_optional_register_expectation(&prefetched_machine, post_condition_failed_register_expectation);

    assert_prefetched_arm_condition_failed_fallthrough_steps(
        &mut prefetched_machine,
        profile,
        |machine| assert_program_status_register(machine, expected_program_status_register),
        |machine| {
            assert_program_status_register(machine, expected_program_status_register);
            assert_saved_program_status_register(machine, expected_saved_program_status_register);
            assert_optional_register_expectation(machine, post_condition_failed_register_expectation);
        },
    );
}

fn assert_arm_condition_failed_exception_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    profile: ArmConditionFailedProfile,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_privilege_mode(expected_program_status_register, ArmPrivilegeMode::System);
    assert!(expected_program_status_register.zero());
    assert!(expected_program_status_register.carry());

    assert_prefetched_arm_condition_failed_source_step(&mut prefetched_machine, profile);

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

fn assert_arm_rom_boundary_condition_failed_exception_prefetch_behavior_for_profile(
    build_machine: fn(u16) -> GbaMachine,
    condition_failed_opcode_bits: u32,
    profile: ArmConditionFailedProfile,
) {
    assert_arm_condition_failed_prefetch_cycle_counts(build_machine, profile);

    let mut prefetched_machine = build_machine(CONDITION_FAILED_PREFETCHED_WAITCNT);
    let expected_program_status_register = read_program_status_register(&prefetched_machine);

    assert_program_status_register_execution_mode(expected_program_status_register, ArmExecutionMode::Arm);
    assert_program_status_register_privilege_mode(expected_program_status_register, ArmPrivilegeMode::System);
    assert!(expected_program_status_register.zero());
    assert!(expected_program_status_register.carry());

    seed_prefetched_arm_condition_failed_machine_after_source_step(&mut prefetched_machine, profile);
    assert_seeded_prefetched_arm_condition_failed_source_state(&prefetched_machine, profile);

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

fn assert_arm_condition_failed_prefetch_cycle_counts(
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

fn assert_prefetched_arm_condition_failed_step(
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

fn assert_prefetched_arm_condition_failed_fallthrough_steps<AfterFirstStep, AfterSecondStep>(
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

fn assert_condition_failed_zero_flag_still_set(machine: &GbaMachine) {
    assert!(
        machine
            .arm7tdmi_register_file()
            .program_status_register()
            .zero()
    );
}

fn assert_optional_register_expectation(
    machine: &GbaMachine,
    register_expectation: Option<RegisterExpectation>,
) {
    if let Some(register_expectation) = register_expectation {
        assert_register_expectation(machine, register_expectation);
    }
}
