pub trait PowerPcInstructionTimingExecutionState {
    fn decrementer_value(&self) -> u32;

    fn time_base_value(&self) -> u64;

    fn set_decrementer_value(
        &mut self,
        decrementer: u32,
    );

    fn set_time_base_value(
        &mut self,
        time_base: u64,
    );
}

pub fn advance_powerpc_instruction_timing<ExecutionState>(execution_state: &mut ExecutionState)
where
    ExecutionState: PowerPcInstructionTimingExecutionState,
{
    execution_state.set_time_base_value(execution_state.time_base_value().wrapping_add(1));
    execution_state.set_decrementer_value(execution_state.decrementer_value().wrapping_sub(1));
}

#[cfg(test)]
mod tests {
    use super::{PowerPcInstructionTimingExecutionState, advance_powerpc_instruction_timing};

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct TestExecutionState {
        decrementer: u32,
        time_base: u64,
    }

    impl PowerPcInstructionTimingExecutionState for TestExecutionState {
        fn decrementer_value(&self) -> u32 {
            self.decrementer
        }

        fn time_base_value(&self) -> u64 {
            self.time_base
        }

        fn set_decrementer_value(
            &mut self,
            decrementer: u32,
        ) {
            self.decrementer = decrementer;
        }

        fn set_time_base_value(
            &mut self,
            time_base: u64,
        ) {
            self.time_base = time_base;
        }
    }

    #[test]
    fn advances_time_base_and_decrementer_by_one_tick() {
        let mut execution_state = TestExecutionState {
            decrementer: 0x0000_0004,
            time_base: 0x0123_4567_89AB_CDEF,
        };

        advance_powerpc_instruction_timing(&mut execution_state);

        assert_eq!(
            execution_state,
            TestExecutionState {
                decrementer: 0x0000_0003,
                time_base: 0x0123_4567_89AB_CDF0,
            }
        );
    }

    #[test]
    fn wraps_decrementer_and_time_base_when_they_underflow_or_overflow() {
        let mut execution_state = TestExecutionState {
            decrementer: 0,
            time_base: u64::MAX,
        };

        advance_powerpc_instruction_timing(&mut execution_state);

        assert_eq!(
            execution_state,
            TestExecutionState {
                decrementer: u32::MAX,
                time_base: 0,
            }
        );
    }
}
