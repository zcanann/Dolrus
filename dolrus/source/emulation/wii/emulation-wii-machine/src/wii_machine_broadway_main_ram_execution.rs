use common_errors::DolrusError;
use emulation_powerpc_broadway::{BroadwayExecutionState, execute_broadway_instructions};
use emulation_powerpc_interpreter::{InterpreterStepBudget, PowerPcInterpreterRunOutcome};

use crate::WiiMachine;

impl WiiMachine {
    /// Executes Broadway instructions by fetching big-endian instruction words from Wii MEM1.
    pub fn execute_broadway_instructions_from_main_ram(
        &self,
        execution_state: &mut BroadwayExecutionState,
        step_budget: InterpreterStepBudget,
    ) -> Result<PowerPcInterpreterRunOutcome, DolrusError> {
        execute_broadway_instructions(execution_state, step_budget, |instruction_address| self.read_main_ram_u32(instruction_address))
    }
}
