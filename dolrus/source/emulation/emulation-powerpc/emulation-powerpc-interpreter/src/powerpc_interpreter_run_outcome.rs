use crate::InterpreterStopReason;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PowerPcInterpreterRunOutcome {
    executed_instruction_count: u64,
    stop_reason: InterpreterStopReason,
}

impl PowerPcInterpreterRunOutcome {
    pub const fn new(
        executed_instruction_count: u64,
        stop_reason: InterpreterStopReason,
    ) -> Self {
        Self {
            executed_instruction_count,
            stop_reason,
        }
    }

    pub const fn executed_instruction_count(self) -> u64 {
        self.executed_instruction_count
    }

    pub const fn stop_reason(self) -> InterpreterStopReason {
        self.stop_reason
    }
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::PowerPcPrivilegeLevel;

    use crate::InterpreterStopReason;

    use super::PowerPcInterpreterRunOutcome;

    #[test]
    fn stores_run_progress_and_stop_reason() {
        let run_outcome = PowerPcInterpreterRunOutcome::new(
            3,
            InterpreterStopReason::WaitingForInterrupt {
                privilege_level: PowerPcPrivilegeLevel::Supervisor,
            },
        );

        assert_eq!(run_outcome.executed_instruction_count(), 3);
        assert_eq!(
            run_outcome.stop_reason(),
            InterpreterStopReason::WaitingForInterrupt {
                privilege_level: PowerPcPrivilegeLevel::Supervisor,
            }
        );
    }
}
