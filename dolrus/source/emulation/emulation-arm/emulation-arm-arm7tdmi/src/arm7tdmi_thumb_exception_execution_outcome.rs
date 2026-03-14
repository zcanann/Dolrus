#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiThumbExceptionExecutionOutcome {
    SoftwareInterrupt { immediate: u8 },
    UndefinedInstruction { comment_field: u8 },
}
