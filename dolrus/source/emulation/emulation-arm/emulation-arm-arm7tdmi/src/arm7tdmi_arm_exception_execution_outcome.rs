#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiArmExceptionExecutionOutcome {
    ConditionFailed,
    SoftwareInterrupt { immediate: u32 },
    UndefinedInstruction { opcode: u32 },
}
