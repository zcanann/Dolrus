use emulation_arm_core::ArmExecutionMode;

use super::super::super::super::GbaMachine;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_register_expectation, assert_register_expectations,
};
use super::super::prefetch_scenarios::RegisterExpectation;
use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;

pub(super) const BASELINE_WAITCNT: u16 = 0x0414;
pub(super) const PREFETCHED_WAITCNT: u16 = 0x4414;

pub(super) const ARM_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
pub(super) const ARM_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_2002;
pub(super) const ARM_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_3003;
pub(super) const ARM_THIRD_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_4004;
pub(super) const ARM_FOURTH_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_5005;
pub(super) const THUMB_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
pub(super) const THUMB_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2202;
pub(super) const THUMB_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2303;
pub(super) const THUMB_THIRD_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2404;
pub(super) const THUMB_FOURTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2505;
pub(super) const THUMB_FIFTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2606;

pub(super) const SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
pub(super) const ARM_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
pub(super) const ARM_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
pub(super) const ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
pub(super) const ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
pub(super) const THUMB_FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
pub(super) const THUMB_SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
pub(super) const THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
pub(super) const THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
pub(super) const THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };
pub(super) const NO_ADDITIONAL_REGISTER_EXPECTATIONS: [RegisterExpectation; 0] = [];

#[derive(Clone, Copy)]
pub(super) struct RomBoundaryFallthroughStepExpectation<'a> {
    pub(super) instruction_address: u32,
    pub(super) opcode_bits: u32,
    pub(super) cycle_count: u32,
    pub(super) register_expectation: RegisterExpectation,
    pub(super) additional_register_expectations: &'a [RegisterExpectation],
    pub(super) prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
}

pub(super) fn assert_rom_boundary_fallthrough_steps(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    step_expectations: &[RomBoundaryFallthroughStepExpectation<'_>],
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
