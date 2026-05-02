#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmExecutionMode {
    Arm,
    Thumb,
}

impl ArmExecutionMode {
    #[inline(always)]
    pub const fn instruction_width_bytes(self) -> u32 {
        match self {
            Self::Arm => 4,
            Self::Thumb => 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ArmExecutionMode;

    #[test]
    fn reports_instruction_width_for_each_mode() {
        assert_eq!(ArmExecutionMode::Arm.instruction_width_bytes(), 4);
        assert_eq!(ArmExecutionMode::Thumb.instruction_width_bytes(), 2);
    }
}
