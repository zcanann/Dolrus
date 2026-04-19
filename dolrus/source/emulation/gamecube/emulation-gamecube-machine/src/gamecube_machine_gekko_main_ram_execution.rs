use common_errors::DolrusError;
use emulation_powerpc_gekko::{GekkoExecutionState, GekkoMemoryAccess, execute_gekko_instructions};
use emulation_powerpc_interpreter::{
    InterpreterStepBudget, PowerPcCaptureMemoryAccess, PowerPcInterpreterExecutionCapture, PowerPcInterpreterRunOutcome, PowerPcMainRamCaptureAddressRange,
    PowerPcMainRamCaptureBuffer, execute_powerpc_instructions_with_capture,
};

use crate::GameCubeMachine;

impl GekkoMemoryAccess for GameCubeMachine {
    fn read_address_translation_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.read_main_ram_u32(address)
    }

    fn write_address_translation_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.write_main_ram_u32(address, value)
    }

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

    /// Executes Gekko instructions from GameCube MEM1 while capturing bounded owner-facing MEM1 reads and writes.
    pub fn execute_gekko_instructions_from_main_ram_with_capture(
        &mut self,
        execution_state: &mut GekkoExecutionState,
        maximum_instruction_count: u64,
        maximum_read_capture_count: usize,
        maximum_write_capture_count: usize,
        capture_address_range: Option<PowerPcMainRamCaptureAddressRange>,
    ) -> Result<PowerPcInterpreterExecutionCapture, DolrusError> {
        execute_powerpc_instructions_with_capture(
            execution_state,
            maximum_instruction_count,
            GameCubeMachineMainRamCaptureMemoryAccess::new(self, maximum_read_capture_count, maximum_write_capture_count, capture_address_range),
            execute_gekko_instructions,
        )
    }
}

struct GameCubeMachineMainRamCaptureMemoryAccess<'machine> {
    machine: &'machine mut GameCubeMachine,
    capture_buffer: PowerPcMainRamCaptureBuffer,
}

impl<'machine> GameCubeMachineMainRamCaptureMemoryAccess<'machine> {
    fn new(
        machine: &'machine mut GameCubeMachine,
        maximum_read_capture_count: usize,
        maximum_write_capture_count: usize,
        capture_address_range: Option<PowerPcMainRamCaptureAddressRange>,
    ) -> Self {
        Self {
            machine,
            capture_buffer: PowerPcMainRamCaptureBuffer::new(maximum_read_capture_count, maximum_write_capture_count, capture_address_range),
        }
    }
}

impl GekkoMemoryAccess for GameCubeMachineMainRamCaptureMemoryAccess<'_> {
    fn read_address_translation_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.machine.read_main_ram_u32(address)
    }

    fn write_address_translation_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.machine.write_main_ram_u32(address, value)
    }

    fn fetch_instruction_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.machine.read_main_ram_u32(address)
    }

    fn read_u8(
        &mut self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        let value = self.machine.read_main_ram_u8(address)?;
        self.capture_buffer.capture_read(address, 1, u32::from(value));
        Ok(value)
    }

    fn read_u16(
        &mut self,
        address: u32,
    ) -> Result<u16, DolrusError> {
        let value = self.machine.read_main_ram_u16(address)?;
        self.capture_buffer.capture_read(address, 2, u32::from(value));
        Ok(value)
    }

    fn read_u32(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        let value = self.machine.read_main_ram_u32(address)?;
        self.capture_buffer.capture_read(address, 4, value);
        Ok(value)
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.capture_buffer.capture_write(address, 1, u32::from(value));
        self.machine.write_main_ram_u8(address, value)
    }

    fn write_u16(
        &mut self,
        address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        self.capture_buffer.capture_write(address, 2, u32::from(value));
        self.machine.write_main_ram_u16(address, value)
    }

    fn write_u32(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.capture_buffer.capture_write(address, 4, value);
        self.machine.write_main_ram_u32(address, value)
    }
}

impl PowerPcCaptureMemoryAccess for GameCubeMachineMainRamCaptureMemoryAccess<'_> {
    fn set_instruction_step_index(
        &mut self,
        instruction_step_index: u64,
    ) {
        self.capture_buffer
            .set_instruction_step_index(instruction_step_index);
    }

    fn has_remaining_capture_capacity(&self) -> bool {
        self.capture_buffer.has_remaining_capture_capacity()
    }

    fn finish(
        self
    ) -> (
        Vec<emulation_powerpc_interpreter::PowerPcMainRamReadCapture>,
        Vec<emulation_powerpc_interpreter::PowerPcMainRamWriteCapture>,
    ) {
        self.capture_buffer.finish()
    }
}
