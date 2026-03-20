use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_register_expectation, assert_register_expectations,
};
use super::super::prefetch_scenarios::RegisterExpectation;

pub(super) const BASELINE_WAITCNT: u16 = 0x0414;
pub(super) const PREFETCHED_WAITCNT: u16 = 0x4414;

pub(super) const ARM_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
pub(super) const ARM_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
pub(super) const ARM_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0008;
pub(super) const ARM_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_000C;
pub(super) const ARM_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0010;
pub(super) const ARM_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0014;
pub(super) const THUMB_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
pub(super) const THUMB_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
pub(super) const THUMB_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
pub(super) const THUMB_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0006;
pub(super) const THUMB_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0008;
pub(super) const THUMB_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_000A;
pub(super) const THUMB_SIXTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_000C;
pub(super) const THUMB_SEVENTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_000E;

pub(super) const ARM_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
pub(super) const ARM_STORE_SOURCE_OPCODE_BITS: u32 = 0xE580_1000;
pub(super) const ARM_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_2002;
pub(super) const ARM_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_3003;
pub(super) const ARM_QUEUE_EXTENSION_LOAD_OPCODE_BITS: u32 = 0xE590_3000;
pub(super) const ARM_THIRD_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_4004;
pub(super) const ARM_FOURTH_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_5005;
pub(super) const ARM_FIFTH_FALLTHROUGH_OPCODE_BITS: u32 = 0xE3A0_6006;
pub(super) const THUMB_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
pub(super) const THUMB_STORE_SOURCE_OPCODE_BITS: u32 = 0x0000_8001;
pub(super) const THUMB_FIRST_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2202;
pub(super) const THUMB_SECOND_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2303;
pub(super) const THUMB_QUEUE_EXTENSION_LOAD_OPCODE_BITS: u32 = 0x0000_6803;
pub(super) const THUMB_THIRD_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2404;
pub(super) const THUMB_FOURTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2505;
pub(super) const THUMB_FIFTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2606;
pub(super) const THUMB_SIXTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2707;
pub(super) const THUMB_SEVENTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2008;
pub(super) const THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_2109;
pub(super) const THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_OPCODE_BITS: u32 = 0x0000_220A;

pub(super) const ARM_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0x1234_5678,
};
pub(super) const ARM_SECOND_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 3,
    value: 0x1234_5678,
};
pub(super) const THUMB_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
pub(super) const THUMB_SECOND_LOAD_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 3,
    value: 0xCAFE_BABE,
};
pub(super) const FIRST_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
pub(super) const SECOND_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
pub(super) const ARM_THIRD_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
pub(super) const ARM_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
pub(super) const ARM_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };
pub(super) const THUMB_THIRD_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
pub(super) const THUMB_FOURTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
pub(super) const THUMB_FIFTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };
pub(super) const THUMB_SIXTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 7, value: 7 };
pub(super) const THUMB_SEVENTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 0, value: 8 };
pub(super) const THUMB_PREFETCH_CAPACITY_EIGHTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 9 };
pub(super) const THUMB_PREFETCH_CAPACITY_NINTH_FALLTHROUGH_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 10 };

pub(super) const ARM_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0014,
};
pub(super) const ARM_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0020,
};
pub(super) const THUMB_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_000C,
};
pub(super) const THUMB_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0014,
};
pub(super) const THUMB_STALE_PREFETCH_STATE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_000E,
};
pub(super) const THUMB_PREFETCH_CAPACITY_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_001A,
};

pub(super) const NO_ADDITIONAL_REGISTER_EXPECTATIONS: [RegisterExpectation; 0] = [];
pub(super) const ARM_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [ARM_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const ARM_QUEUE_EXTENSION_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const THUMB_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [THUMB_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const THUMB_QUEUE_EXTENSION_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_QUEUE_EXTENSION_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const THUMB_STALE_PREFETCH_STATE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_STALE_PREFETCH_STATE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const THUMB_PREFETCH_CAPACITY_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_PREFETCH_CAPACITY_FINAL_PROGRAM_COUNTER_EXPECTATION];

#[derive(Clone, Copy)]
pub(super) struct NonRomFallthroughStepExpectation<'a> {
    pub(super) instruction_address: u32,
    pub(super) opcode_bits: u32,
    pub(super) cycle_count: u32,
    pub(super) register_expectation: RegisterExpectation,
    pub(super) additional_register_expectations: &'a [RegisterExpectation],
    pub(super) prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
}

pub(super) fn assert_non_rom_fallthrough_steps(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    step_expectations: &[NonRomFallthroughStepExpectation<'_>],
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
