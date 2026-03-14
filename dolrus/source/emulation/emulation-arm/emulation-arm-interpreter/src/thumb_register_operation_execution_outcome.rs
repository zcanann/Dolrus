use emulation_arm_core::ArmExecutionMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbRegisterOperationExecutionOutcome {
    RegisterWrite {
        register_index: usize,
    },
    ProgramCounterWrite {
        target_instruction_address: u32,
        target_execution_mode: ArmExecutionMode,
    },
    BranchTaken {
        target_instruction_address: u32,
        target_execution_mode: ArmExecutionMode,
    },
    StatusOnly,
}
