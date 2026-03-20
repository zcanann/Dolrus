use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation,
};
use super::super::prefetch_scenarios::RegisterExpectation;

pub(in super::super) const BASELINE_WAITCNT: u16 = 0x0414;
pub(in super::super) const PREFETCHED_WAITCNT: u16 = 0x4414;

#[derive(Clone, Copy)]
pub(in super::super) struct TwoStepInternalWaitPrefetchProfile {
    pub(in super::super) instruction_execution_mode: ArmExecutionMode,
    pub(in super::super) source_instruction_address: u32,
    pub(in super::super) first_fallthrough_instruction_address: u32,
    pub(in super::super) source_opcode_bits: u32,
    pub(in super::super) first_fallthrough_opcode_bits: u32,
    pub(in super::super) baseline_cycle_counts: [u32; 2],
    pub(in super::super) prefetched_cycle_counts: [u32; 2],
    pub(in super::super) source_register_expectation: RegisterExpectation,
    pub(in super::super) first_fallthrough_register_expectation: RegisterExpectation,
    pub(in super::super) post_source_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    pub(in super::super) post_first_fallthrough_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    pub(in super::super) final_program_counter_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(in super::super) struct ThreeStepInternalWaitPrefetchProfile {
    pub(in super::super) instruction_execution_mode: ArmExecutionMode,
    pub(in super::super) source_instruction_address: u32,
    pub(in super::super) first_fallthrough_instruction_address: u32,
    pub(in super::super) second_fallthrough_instruction_address: u32,
    pub(in super::super) source_opcode_bits: u32,
    pub(in super::super) first_fallthrough_opcode_bits: u32,
    pub(in super::super) second_fallthrough_opcode_bits: u32,
    pub(in super::super) baseline_cycle_counts: [u32; 3],
    pub(in super::super) prefetched_cycle_counts: [u32; 3],
    pub(in super::super) source_register_expectation: RegisterExpectation,
    pub(in super::super) first_fallthrough_register_expectation: RegisterExpectation,
    pub(in super::super) second_fallthrough_register_expectation: RegisterExpectation,
    pub(in super::super) post_source_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    pub(in super::super) post_first_fallthrough_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    pub(in super::super) post_second_fallthrough_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    pub(in super::super) final_program_counter_expectation: RegisterExpectation,
}

pub(in super::super) fn assert_two_step_internal_wait_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    profile: TwoStepInternalWaitPrefetchProfile,
) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        profile.baseline_cycle_counts,
        profile.prefetched_cycle_counts,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        profile.instruction_execution_mode,
        profile.source_instruction_address,
        profile.source_opcode_bits,
        profile.prefetched_cycle_counts[0],
    );
    assert_register_expectation(&prefetched_machine, profile.source_register_expectation);
    assert_game_pak_prefetch_state(&prefetched_machine, profile.post_source_prefetch_state);

    assert_next_instruction_step(
        &mut prefetched_machine,
        profile.instruction_execution_mode,
        profile.first_fallthrough_instruction_address,
        profile.first_fallthrough_opcode_bits,
        profile.prefetched_cycle_counts[1],
    );
    assert_register_expectation(&prefetched_machine, profile.first_fallthrough_register_expectation);
    assert_game_pak_prefetch_state(&prefetched_machine, profile.post_first_fallthrough_prefetch_state);
    assert_register_expectation(&prefetched_machine, profile.final_program_counter_expectation);
}

pub(in super::super) fn assert_three_step_internal_wait_prefetch_behavior(
    build_machine: fn(u16) -> GbaMachine,
    profile: ThreeStepInternalWaitPrefetchProfile,
) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        profile.baseline_cycle_counts,
        profile.prefetched_cycle_counts,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        profile.instruction_execution_mode,
        profile.source_instruction_address,
        profile.source_opcode_bits,
        profile.prefetched_cycle_counts[0],
    );
    assert_register_expectation(&prefetched_machine, profile.source_register_expectation);
    assert_game_pak_prefetch_state(&prefetched_machine, profile.post_source_prefetch_state);

    assert_next_instruction_step(
        &mut prefetched_machine,
        profile.instruction_execution_mode,
        profile.first_fallthrough_instruction_address,
        profile.first_fallthrough_opcode_bits,
        profile.prefetched_cycle_counts[1],
    );
    assert_register_expectation(&prefetched_machine, profile.first_fallthrough_register_expectation);
    assert_game_pak_prefetch_state(&prefetched_machine, profile.post_first_fallthrough_prefetch_state);

    assert_next_instruction_step(
        &mut prefetched_machine,
        profile.instruction_execution_mode,
        profile.second_fallthrough_instruction_address,
        profile.second_fallthrough_opcode_bits,
        profile.prefetched_cycle_counts[2],
    );
    assert_register_expectation(&prefetched_machine, profile.second_fallthrough_register_expectation);
    assert_game_pak_prefetch_state(&prefetched_machine, profile.post_second_fallthrough_prefetch_state);
    assert_register_expectation(&prefetched_machine, profile.final_program_counter_expectation);
}
