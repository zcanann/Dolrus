#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmMultiplyExecutionOutcome {
    ConditionFailed,
    RegisterWrite {
        register_index: usize,
        value: u32,
    },
    RegisterPairWrite {
        low_register_index: usize,
        low_value: u32,
        high_register_index: usize,
        high_value: u32,
    },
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

    #[test]
    fn stores_register_pair_write_context_for_long_multiply_steps() {
        let multiply_execution_outcome = ArmMultiplyExecutionOutcome::RegisterPairWrite {
            low_register_index: 4,
            low_value: 0x1234_5678,
            high_register_index: 5,
            high_value: 0x9ABC_DEF0,
        };

        assert_eq!(
            multiply_execution_outcome,
            ArmMultiplyExecutionOutcome::RegisterPairWrite {
                low_register_index: 4,
                low_value: 0x1234_5678,
                high_register_index: 5,
                high_value: 0x9ABC_DEF0,
            }
        );
    }
}
