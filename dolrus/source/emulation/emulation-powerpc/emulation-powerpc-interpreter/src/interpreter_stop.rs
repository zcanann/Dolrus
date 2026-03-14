use emulation_powerpc_core::machine_state_register::PowerPcPrivilegeLevel;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InterpreterStepBudget(u64);

impl InterpreterStepBudget {
    pub fn new(instruction_count: u64) -> Self {
        Self(instruction_count)
    }

    pub fn instruction_count(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InterpreterStopReason {
    BudgetExhausted,
    WaitingForInterrupt { privilege_level: PowerPcPrivilegeLevel },
}

#[cfg(test)]
mod tests {
    use emulation_powerpc_core::machine_state_register::PowerPcPrivilegeLevel;

    use super::{InterpreterStepBudget, InterpreterStopReason};

    #[test]
    fn stores_step_budget() {
        let interpreter_step_budget = InterpreterStepBudget::new(512);

        assert_eq!(interpreter_step_budget.instruction_count(), 512);
    }

    #[test]
    fn stores_stop_reason_context() {
        let interpreter_stop_reason = InterpreterStopReason::WaitingForInterrupt {
            privilege_level: PowerPcPrivilegeLevel::Supervisor,
        };

        assert_eq!(
            interpreter_stop_reason,
            InterpreterStopReason::WaitingForInterrupt {
                privilege_level: PowerPcPrivilegeLevel::Supervisor,
            }
        );
    }
}
