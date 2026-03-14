use emulation_arm_core::ArmExecutionMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbRegisterOperationExecutionOutcome {
    RegisterWrite {
        register_index: usize,
        value: u32,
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

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;

    use super::ThumbRegisterOperationExecutionOutcome;

    #[test]
    fn stores_thumb_control_transfer_context_for_future_interpreter_steps() {
        let execution_outcome = ThumbRegisterOperationExecutionOutcome::BranchTaken {
            target_instruction_address: 0x0800_0100,
            target_execution_mode: ArmExecutionMode::Arm,
        };

        assert_eq!(
            execution_outcome,
            ThumbRegisterOperationExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_0100,
                target_execution_mode: ArmExecutionMode::Arm,
            }
        );
    }
}
