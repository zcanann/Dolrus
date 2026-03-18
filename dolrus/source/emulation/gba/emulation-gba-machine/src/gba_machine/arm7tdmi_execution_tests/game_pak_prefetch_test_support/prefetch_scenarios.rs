use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode};

pub(in super::super) use super::super::execution_test_support::GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS;
use super::super::execution_test_support::{
    ArmGamePakPrefetchControlTransferScenario, GamePakPrefetchTargetOpcode, ThumbGamePakPrefetchControlTransferScenario,
};

const EMPTY_REGISTER_WRITES: &[(usize, u32)] = &[];
const ARM_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS)];
const ARM_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)];
const THUMB_BRANCH_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xE00D];
const THUMB_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xF000, 0xF80D];
const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_CONTROL_TRANSFER_OPCODES: &[u16] = &[0x46C7];
const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(8, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)];
const THUMB_BRANCH_EXCHANGE_TO_ARM_CONTROL_TRANSFER_OPCODES: &[u16] = &[0x4718];
const THUMB_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS)];
const ARM_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
const THUMB_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
const ARM_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const THUMB_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
const ARM_SINGLE_CONTROL_TRANSFER_TARGET_CYCLE_COUNT: u32 = 6;
const THUMB_SINGLE_CONTROL_TRANSFER_TARGET_CYCLE_COUNT: u32 = 3;
const SINGLE_CONTROL_TRANSFER_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};

pub(in super::super) const ARM_BRANCH_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> = ArmGamePakPrefetchControlTransferScenario {
    control_transfer_opcode: 0xEA00_0005,
    target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
    register_writes: EMPTY_REGISTER_WRITES,
};
pub(in super::super) const ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xEB00_0005,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_5005),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super) const ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE1A0_F002,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_6006),
        register_writes: ARM_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(in super::super) const ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE12F_FF13,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
        register_writes: ARM_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES,
    };
pub(in super::super) const THUMB_BRANCH_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_BRANCH_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
    register_writes: EMPTY_REGISTER_WRITES,
};
pub(in super::super) const THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super) const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(in super::super) const THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_BRANCH_EXCHANGE_TO_ARM_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
        register_writes: THUMB_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES,
    };

pub(in super::super) fn arm_single_control_transfer_prefetch_expectation(
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_register_expectation: RegisterExpectation,
) -> SingleControlTransferPrefetchExpectation {
    let (target_execution_mode, target_opcode_bits, target_cycle_count) = single_control_transfer_target_expectation(scenario.target_opcode);

    SingleControlTransferPrefetchExpectation {
        source_execution_mode: ArmExecutionMode::Arm,
        source_opcode_bits: ARM_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS,
        source_register_expectation: SINGLE_CONTROL_TRANSFER_SOURCE_REGISTER_EXPECTATION,
        control_transfer_execution_mode: ArmExecutionMode::Arm,
        control_transfer_instruction_address: ARM_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        control_transfer_opcode_bits: scenario.control_transfer_opcode,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectation,
        target_execution_mode,
        target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

pub(in super::super) fn thumb_single_control_transfer_prefetch_expectation(
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_register_expectation: RegisterExpectation,
) -> SingleControlTransferPrefetchExpectation {
    assert_eq!(scenario.control_transfer_opcodes.len(), 1);

    let (target_execution_mode, target_opcode_bits, target_cycle_count) = single_control_transfer_target_expectation(scenario.target_opcode);

    SingleControlTransferPrefetchExpectation {
        source_execution_mode: ArmExecutionMode::Thumb,
        source_opcode_bits: THUMB_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS,
        source_register_expectation: SINGLE_CONTROL_TRANSFER_SOURCE_REGISTER_EXPECTATION,
        control_transfer_execution_mode: ArmExecutionMode::Thumb,
        control_transfer_instruction_address: THUMB_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        control_transfer_opcode_bits: u32::from(scenario.control_transfer_opcodes[0]),
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectation,
        target_execution_mode,
        target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

#[derive(Clone, Copy)]
pub(in super::super) struct RegisterExpectation {
    pub register_index: usize,
    pub value: u32,
}

#[derive(Clone, Copy)]
pub(in super::super) struct SingleControlTransferPrefetchExpectation {
    pub source_execution_mode: ArmExecutionMode,
    pub source_opcode_bits: u32,
    pub source_register_expectation: RegisterExpectation,
    pub control_transfer_execution_mode: ArmExecutionMode,
    pub control_transfer_instruction_address: u32,
    pub control_transfer_opcode_bits: u32,
    pub baseline_control_transfer_cycles: u32,
    pub prefetched_control_transfer_cycles: u32,
    pub post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    pub post_control_transfer_register_expectation: Option<RegisterExpectation>,
    pub target_execution_mode: ArmExecutionMode,
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(in super::super) struct StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    pub control_transfer_opcode_bits: u32,
    pub baseline_control_transfer_cycles: u32,
    pub prefetched_control_transfer_cycles: u32,
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(in super::super) struct BlockTransferProgramCounterControlTransferPrefetchExpectation<'expectation> {
    pub instruction_execution_mode: ArmExecutionMode,
    pub instruction_address: u32,
    pub opcode_bits: u32,
    pub baseline_control_transfer_cycles: u32,
    pub prefetched_control_transfer_cycles: u32,
    pub post_control_transfer_execution_mode: ArmExecutionMode,
    pub post_control_transfer_register_expectations: &'expectation [(usize, u32)],
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(in super::super) struct ThumbBranchWithLinkControlTransferPrefetchExpectation {
    pub branch_prefix_opcode_bits: u32,
    pub baseline_branch_prefix_cycles: u32,
    pub prefetched_branch_prefix_cycles: u32,
    pub branch_prefix_link_register_value: u32,
    pub branch_suffix_opcode_bits: u32,
    pub baseline_branch_suffix_cycles: u32,
    pub prefetched_branch_suffix_cycles: u32,
    pub branch_suffix_link_register_value: u32,
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(in super::super) struct ExceptionPrefetchExpectation {
    pub exception_opcode_bits: u32,
    pub vector_instruction_address: u32,
    pub vector_opcode_bits: u32,
    pub target_register_expectation: RegisterExpectation,
    pub expected_privilege_mode: ArmPrivilegeMode,
}

fn single_control_transfer_target_expectation(target_opcode: GamePakPrefetchTargetOpcode) -> (ArmExecutionMode, u32, u32) {
    match target_opcode {
        GamePakPrefetchTargetOpcode::Arm(opcode_bits) => (ArmExecutionMode::Arm, opcode_bits, ARM_SINGLE_CONTROL_TRANSFER_TARGET_CYCLE_COUNT),
        GamePakPrefetchTargetOpcode::Thumb(opcode_bits) => (
            ArmExecutionMode::Thumb,
            u32::from(opcode_bits),
            THUMB_SINGLE_CONTROL_TRANSFER_TARGET_CYCLE_COUNT,
        ),
    }
}
