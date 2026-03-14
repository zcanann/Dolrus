use emulation_arm_core::ArmProgramStatusRegister;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmProgramStatusTransferExecutionOutcome {
    ConditionFailed,
    RegisterWrite { register_index: usize, value: u32 },
    CurrentProgramStatusRegisterWrite { value: ArmProgramStatusRegister },
    SavedProgramStatusRegisterWrite { value: ArmProgramStatusRegister },
}
