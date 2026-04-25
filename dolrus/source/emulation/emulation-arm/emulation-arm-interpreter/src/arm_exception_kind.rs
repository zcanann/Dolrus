use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmExceptionKind {
    InterruptRequest,
    SoftwareInterrupt,
    UndefinedInstruction,
}

impl ArmExceptionKind {
    pub const fn target_privilege_mode(self) -> ArmPrivilegeMode {
        match self {
            Self::InterruptRequest => ArmPrivilegeMode::Irq,
            Self::SoftwareInterrupt => ArmPrivilegeMode::Supervisor,
            Self::UndefinedInstruction => ArmPrivilegeMode::Undefined,
        }
    }

    pub const fn return_link_register_value(
        self,
        program_counter: u32,
        execution_mode: ArmExecutionMode,
    ) -> u32 {
        match self {
            Self::InterruptRequest => match execution_mode {
                ArmExecutionMode::Arm => program_counter.wrapping_sub(ArmExecutionMode::Arm.instruction_width_bytes()),
                ArmExecutionMode::Thumb => program_counter,
            },
            Self::SoftwareInterrupt | Self::UndefinedInstruction => {
                let instruction_width_bytes = execution_mode.instruction_width_bytes();
                program_counter.wrapping_sub(instruction_width_bytes)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ArmExecutionMode, ArmPrivilegeMode};

    use super::ArmExceptionKind;

    #[test]
    fn maps_exceptions_to_target_modes() {
        assert_eq!(ArmExceptionKind::InterruptRequest.target_privilege_mode(), ArmPrivilegeMode::Irq);
        assert_eq!(ArmExceptionKind::SoftwareInterrupt.target_privilege_mode(), ArmPrivilegeMode::Supervisor);
        assert_eq!(ArmExceptionKind::UndefinedInstruction.target_privilege_mode(), ArmPrivilegeMode::Undefined);
    }

    #[test]
    fn calculates_irq_link_register_from_the_already_advanced_program_counter() {
        assert_eq!(
            ArmExceptionKind::InterruptRequest.return_link_register_value(0x0800_0104, ArmExecutionMode::Thumb),
            0x0800_0104
        );
        assert_eq!(
            ArmExceptionKind::InterruptRequest.return_link_register_value(0x0800_010C, ArmExecutionMode::Arm),
            0x0800_0108
        );
    }

    #[test]
    fn calculates_non_irq_link_registers_from_the_current_instruction_width() {
        assert_eq!(
            ArmExceptionKind::SoftwareInterrupt.return_link_register_value(0x0800_0102, ArmExecutionMode::Thumb),
            0x0800_0100
        );
        assert_eq!(
            ArmExceptionKind::UndefinedInstruction.return_link_register_value(0x0800_0108, ArmExecutionMode::Arm),
            0x0800_0104
        );
    }
}
