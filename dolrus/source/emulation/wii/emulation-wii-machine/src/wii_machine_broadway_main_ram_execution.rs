use common_errors::DolrusError;
use emulation_powerpc_broadway::{BroadwayExecutionState, BroadwayMemoryAccess, execute_broadway_instructions};
use emulation_powerpc_interpreter::{InterpreterStepBudget, PowerPcInterpreterRunOutcome};

use crate::WiiMachine;

impl BroadwayMemoryAccess for WiiMachine {
    fn read_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.read_main_ram_u32(address)
    }

    fn write_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.write_main_ram_u32(address, value)
    }
}

impl WiiMachine {
    /// Executes Broadway instructions by fetching big-endian instruction words from Wii MEM1.
    pub fn execute_broadway_instructions_from_main_ram(
        &mut self,
        execution_state: &mut BroadwayExecutionState,
        step_budget: InterpreterStepBudget,
    ) -> Result<PowerPcInterpreterRunOutcome, DolrusError> {
        execute_broadway_instructions(execution_state, step_budget, self)
    }
}
