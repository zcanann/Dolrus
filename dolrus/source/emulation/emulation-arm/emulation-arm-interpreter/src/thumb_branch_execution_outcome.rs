use emulation_arm_core::ArmExecutionMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbBranchExecutionOutcome {
    ConditionFailed,
    BranchTaken {
        target_instruction_address: u32,
        target_execution_mode: ArmExecutionMode,
    },
    LinkRegisterWrite {
        link_register_value: u32,
    },
}
