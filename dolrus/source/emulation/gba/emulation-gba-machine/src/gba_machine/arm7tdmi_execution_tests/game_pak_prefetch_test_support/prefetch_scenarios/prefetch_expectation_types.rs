use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode};

#[derive(Clone, Copy)]
pub(in super::super::super) enum ArmProgramCounterLoadWriteback {
    Disabled,
    Enabled,
}

#[derive(Clone, Copy)]
pub(in super::super::super) struct ArmProgramCounterLoadPrefetchScenario {
    pub region: ArmProgramCounterLoadPrefetchRegion,
    pub target: ArmProgramCounterLoadPrefetchTarget,
    pub opcode_bits: u32,
    pub writeback: ArmProgramCounterLoadWriteback,
}

#[derive(Clone, Copy)]
pub(in super::super::super) enum ArmProgramCounterLoadPrefetchRegion {
    NonRom,
    Rom0ToRom1,
    Rom1ToRom2,
}

#[derive(Clone, Copy)]
pub(in super::super::super) enum ArmProgramCounterLoadPrefetchTarget {
    GamePak,
    Bios,
}

#[derive(Clone, Copy)]
pub(in super::super::super) struct RegisterExpectation {
    pub register_index: usize,
    pub value: u32,
}

#[derive(Clone, Copy)]
pub(in super::super::super) struct SingleControlTransferPrefetchExpectation {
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
pub(in super::super::super) struct RomBoundarySingleControlTransferPrefetchExpectation {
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
pub(in super::super::super) struct StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    pub control_transfer_opcode_bits: u32,
    pub baseline_control_transfer_cycles: u32,
    pub prefetched_control_transfer_cycles: u32,
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(in super::super::super) struct BlockTransferProgramCounterControlTransferPrefetchExpectation<'expectation> {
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
pub(in super::super::super) struct ThumbBranchWithLinkControlTransferPrefetchExpectation {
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
pub(in super::super::super) struct ExceptionPrefetchExpectation {
    pub exception_opcode_bits: u32,
    pub vector_instruction_address: u32,
    pub vector_opcode_bits: u32,
    pub target_register_expectation: RegisterExpectation,
    pub expected_privilege_mode: ArmPrivilegeMode,
}
