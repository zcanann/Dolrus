#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmMultiplyExecutionOutcome {
    ConditionFailed,
    RegisterWrite { register_index: usize, value: u32 },
    NoWrite,
}

#[cfg(test)]
mod tests {
    use super::ArmMultiplyExecutionOutcome;

    #[test]
    fn stores_register_write_context_for_future_interpreter_steps() {
        let multiply_execution_outcome = ArmMultiplyExecutionOutcome::RegisterWrite {
            register_index: 4,
            value: 0x1234_5678,
        };

        assert_eq!(
            multiply_execution_outcome,
            ArmMultiplyExecutionOutcome::RegisterWrite {
                register_index: 4,
                value: 0x1234_5678,
            }
        );
    }
}
