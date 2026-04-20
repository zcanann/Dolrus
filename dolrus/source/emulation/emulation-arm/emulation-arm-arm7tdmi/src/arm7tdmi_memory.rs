use common_errors::DolrusError;

use crate::Arm7tdmiMemoryAccessWidth;

/// Describes the CPU-visible ARM7TDMI memory access surface.
pub trait Arm7tdmiMemory {
    fn load_byte_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.load(address, Arm7tdmiMemoryAccessWidth::Byte)
    }

    fn load_halfword_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.load(address, Arm7tdmiMemoryAccessWidth::Halfword)
    }

    fn load_word_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.load(address, Arm7tdmiMemoryAccessWidth::Word)
    }

    fn store_byte_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store(address, Arm7tdmiMemoryAccessWidth::Byte, value)
    }

    fn store_halfword_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store(address, Arm7tdmiMemoryAccessWidth::Halfword, value)
    }

    fn store_word_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store(address, Arm7tdmiMemoryAccessWidth::Word, value)
    }

    fn load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError>;

    fn store(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError>;
}
