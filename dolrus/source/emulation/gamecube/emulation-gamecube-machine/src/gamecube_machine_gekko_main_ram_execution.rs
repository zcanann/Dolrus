use common_errors::DolrusError;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoMemoryAccess, execute_gekko_instructions};
use emulation_powerpc_interpreter::{
    InterpreterStepBudget, InterpreterStopReason, PowerPcInterpreterExecutionCapture, PowerPcInterpreterRunOutcome, PowerPcMainRamWriteCapture,
};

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
    /// Reads one big-endian instruction word from GameCube MEM1 for owner-visible stepped execution tracing.
    pub fn read_gekko_instruction_word_from_main_ram(
        &self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.read_main_ram_u32(address)
    }

    /// Executes Gekko instructions by fetching big-endian instruction words from GameCube MEM1.
    pub fn execute_gekko_instructions_from_main_ram(
        &mut self,
        execution_state: &mut GekkoExecutionState,
        maximum_instruction_count: u64,
    ) -> Result<PowerPcInterpreterRunOutcome, DolrusError> {
        execute_gekko_instructions(execution_state, InterpreterStepBudget::new(maximum_instruction_count), self)
    }

    /// Executes Gekko instructions from GameCube MEM1 while capturing a bounded owner-facing write log.
    pub fn execute_gekko_instructions_from_main_ram_with_write_capture(
        &mut self,
        execution_state: &mut GekkoExecutionState,
        maximum_instruction_count: u64,
        maximum_write_capture_count: usize,
    ) -> Result<PowerPcInterpreterExecutionCapture, DolrusError> {
        let mut write_capture_memory_access = GameCubeMachineMainRamWriteCaptureMemoryAccess::new(self, maximum_write_capture_count);
        let mut executed_instruction_count = 0;
        let mut final_stop_reason = InterpreterStopReason::BudgetExhausted;

        while executed_instruction_count < maximum_instruction_count && write_capture_memory_access.has_remaining_write_capture_capacity() {
            write_capture_memory_access.set_instruction_step_index(executed_instruction_count);
            let step_outcome = execute_gekko_instructions(execution_state, InterpreterStepBudget::new(1), &mut write_capture_memory_access)?;
            executed_instruction_count += step_outcome.executed_instruction_count();
            final_stop_reason = step_outcome.stop_reason();

            if step_outcome.executed_instruction_count() == 0 || step_outcome.stop_reason() != InterpreterStopReason::BudgetExhausted {
                return Ok(PowerPcInterpreterExecutionCapture::new(
                    PowerPcInterpreterRunOutcome::new(executed_instruction_count, final_stop_reason),
                    write_capture_memory_access.finish(),
                ));
            }
        }

        let remaining_instruction_count = maximum_instruction_count.saturating_sub(executed_instruction_count);
        if remaining_instruction_count > 0 {
            let remaining_outcome = execute_gekko_instructions(
                execution_state,
                InterpreterStepBudget::new(remaining_instruction_count),
                &mut write_capture_memory_access,
            )?;
            executed_instruction_count += remaining_outcome.executed_instruction_count();
            final_stop_reason = remaining_outcome.stop_reason();
        }

        Ok(PowerPcInterpreterExecutionCapture::new(
            PowerPcInterpreterRunOutcome::new(executed_instruction_count, final_stop_reason),
            write_capture_memory_access.finish(),
        ))
    }
}

struct GameCubeMachineMainRamWriteCaptureMemoryAccess<'machine> {
    machine: &'machine mut GameCubeMachine,
    instruction_step_index: u64,
    remaining_write_capture_capacity: usize,
    captured_writes: Vec<PowerPcMainRamWriteCapture>,
}

impl<'machine> GameCubeMachineMainRamWriteCaptureMemoryAccess<'machine> {
    fn new(
        machine: &'machine mut GameCubeMachine,
        maximum_write_capture_count: usize,
    ) -> Self {
        Self {
            machine,
            instruction_step_index: 0,
            remaining_write_capture_capacity: maximum_write_capture_count,
            captured_writes: Vec::with_capacity(maximum_write_capture_count),
        }
    }

    fn set_instruction_step_index(
        &mut self,
        instruction_step_index: u64,
    ) {
        self.instruction_step_index = instruction_step_index;
    }

    const fn has_remaining_write_capture_capacity(&self) -> bool {
        self.remaining_write_capture_capacity > 0
    }

    fn capture_write(
        &mut self,
        address: u32,
        byte_width: u8,
        value: u32,
    ) {
        if self.remaining_write_capture_capacity == 0 {
            return;
        }

        self.captured_writes
            .push(PowerPcMainRamWriteCapture::new(self.instruction_step_index, address, byte_width, value));
        self.remaining_write_capture_capacity -= 1;
    }

    fn finish(self) -> Vec<PowerPcMainRamWriteCapture> {
        self.captured_writes
    }
}

impl GekkoMemoryAccess for GameCubeMachineMainRamWriteCaptureMemoryAccess<'_> {
    fn read_u8(
        &mut self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        self.machine.read_main_ram_u8(address)
    }

    fn read_u16(
        &mut self,
        address: u32,
    ) -> Result<u16, DolrusError> {
        self.machine.read_main_ram_u16(address)
    }

    fn read_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.machine.read_main_ram_u32(address)
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.capture_write(address, 1, u32::from(value));
        self.machine.write_main_ram_u8(address, value)
    }

    fn write_u16(
        &mut self,
        address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        self.capture_write(address, 2, u32::from(value));
        self.machine.write_main_ram_u16(address, value)
    }

    fn write_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.capture_write(address, 4, value);
        self.machine.write_main_ram_u32(address, value)
    }
}
