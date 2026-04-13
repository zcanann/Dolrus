use common_errors::DolrusError;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoMemoryAccess, execute_gekko_instructions};
use emulation_powerpc_interpreter::{InterpreterStepBudget, PowerPcInterpreterRunOutcome};

use crate::GameCubeMachine;

impl GekkoMemoryAccess for GameCubeMachine {
    fn read_u8(
        &mut self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        self.read_main_ram_u8(address)
    }

    fn read_u16(
        &mut self,
        address: u32,
    ) -> Result<u16, DolrusError> {
        self.read_main_ram_u16(address)
    }

    fn read_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.read_main_ram_u32(address)
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.write_main_ram_u8(address, value)
    }

    fn write_u16(
        &mut self,
        address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        self.write_main_ram_u16(address, value)
    }

    fn write_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.write_main_ram_u32(address, value)
    }
}

impl GameCubeMachine {
    /// Executes Gekko instructions by fetching big-endian instruction words from GameCube MEM1.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn execute_gekko_instructions_from_main_ram(
        &mut self,
        execution_state: &mut GekkoExecutionState,
        step_budget: InterpreterStepBudget,
    ) -> Result<PowerPcInterpreterRunOutcome, DolrusError> {
        execute_gekko_instructions(execution_state, step_budget, self)
    }
}
