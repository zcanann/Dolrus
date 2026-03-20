use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation, assert_register_expectations,
};
use super::super::prefetch_scenarios::RegisterExpectation;

pub(super) const BASELINE_WAITCNT: u16 = 0x0414;
pub(super) const PREFETCHED_WAITCNT: u16 = 0x4414;

pub(super) const ARM_LITERAL_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0x1234_5678,
};
pub(super) const THUMB_LITERAL_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
pub(super) const ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
pub(super) const ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
pub(super) const THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = THUMB_LITERAL_LOAD_REGISTER_EXPECTATION;
pub(super) const THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
pub(super) const THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
pub(super) const THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };

pub(super) const ARM_BOUNDARY_LITERAL_LOAD_OPCODE_BITS: u32 = 0xE59F_1004;
pub(super) const ARM_BOUNDARY_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_2002;
pub(super) const ARM_BOUNDARY_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_3003;
pub(super) const THUMB_BOUNDARY_LITERAL_LOAD_OPCODE_BITS: u32 = 0x0000_4902;
pub(super) const THUMB_BOUNDARY_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_0000;
pub(super) const THUMB_BOUNDARY_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2202;
pub(super) const THUMB_BOUNDARY_THIRD_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2303;
pub(super) const THUMB_BOUNDARY_FOURTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2404;

pub(super) const NO_ADDITIONAL_REGISTER_EXPECTATIONS: [RegisterExpectation; 0] = [];

#[derive(Clone, Copy)]
pub(super) struct LiteralLoadStepExpectation<'a> {
    pub(super) instruction_address: u32,
    pub(super) opcode_bits: u32,
    pub(super) cycle_count: u32,
    pub(super) register_expectation: RegisterExpectation,
    pub(super) additional_register_expectations: &'a [RegisterExpectation],
    pub(super) prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
}

pub(super) fn assert_literal_load_prefetch_cycle_counts<const STEP_COUNT: usize>(
    build_machine: fn(u16) -> GbaMachine,
    baseline_cycle_counts: [u32; STEP_COUNT],
    prefetched_cycle_counts: [u32; STEP_COUNT],
) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        baseline_cycle_counts,
        prefetched_cycle_counts,
    );
}

pub(super) fn assert_literal_load_steps(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    step_expectations: &[LiteralLoadStepExpectation<'_>],
) {
    for step_expectation in step_expectations {
        assert_next_instruction_step(
            machine,
            execution_mode,
            step_expectation.instruction_address,
            step_expectation.opcode_bits,
            step_expectation.cycle_count,
        );
        assert_register_expectation(machine, step_expectation.register_expectation);
        assert_register_expectations(machine, step_expectation.additional_register_expectations);
        assert_game_pak_prefetch_state(machine, step_expectation.prefetch_state);
    }
}
