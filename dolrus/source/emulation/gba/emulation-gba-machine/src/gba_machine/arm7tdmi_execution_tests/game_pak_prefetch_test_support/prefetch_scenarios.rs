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
    pub baseline_source_cycles: u32,
    pub prefetched_source_cycles: u32,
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
