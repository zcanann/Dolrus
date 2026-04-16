#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PowerPcMainRamWriteCapture {
    instruction_step_index: u64,
    address: u32,
    byte_width: u8,
    value: u32,
}

impl PowerPcMainRamWriteCapture {
    pub const fn new(
        instruction_step_index: u64,
        address: u32,
        byte_width: u8,
        value: u32,
    ) -> Self {
        Self {
            instruction_step_index,
            address,
            byte_width,
            value,
        }
    }

    pub const fn instruction_step_index(&self) -> u64 {
        self.instruction_step_index
    }

    pub const fn address(&self) -> u32 {
        self.address
    }

    pub const fn byte_width(&self) -> u8 {
        self.byte_width
    }

    pub const fn value(&self) -> u32 {
        self.value
    }
}
