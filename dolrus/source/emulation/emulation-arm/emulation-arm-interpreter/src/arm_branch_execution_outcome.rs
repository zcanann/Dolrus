use emulation_arm_core::ArmExecutionMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmBranchExecutionOutcome {
    ConditionFailed,
    BranchTaken {
        target_instruction_address: u32,
        target_execution_mode: ArmExecutionMode,
        link_register_value: Option<u32>,
    },
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;

    use super::ArmBranchExecutionOutcome;

    #[test]
    fn stores_branch_context_for_future_interpreter_steps() {
        let branch_execution_outcome = ArmBranchExecutionOutcome::BranchTaken {
            target_instruction_address: 0x0800_0100,
            target_execution_mode: ArmExecutionMode::Thumb,
            link_register_value: Some(0x0800_0004),
        };

        assert_eq!(
            branch_execution_outcome,
            ArmBranchExecutionOutcome::BranchTaken {
                target_instruction_address: 0x0800_0100,
                target_execution_mode: ArmExecutionMode::Thumb,
                link_register_value: Some(0x0800_0004),
            }
        );
    }
}
