use emulation_arm_core::ArmExecutionMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmDataProcessingImmediateExecutionOutcome {
    ConditionFailed,
    RegisterWrite {
        register_index: usize,
        value: u32,
    },
    ProgramCounterWrite {
        target_instruction_address: u32,
        target_execution_mode: ArmExecutionMode,
    },
    StatusOnly,
}
