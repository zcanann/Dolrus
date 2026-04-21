use common_errors::DolrusError;

use crate::Arm7tdmiMemoryAccessWidth;

/// Describes the CPU-visible ARM7TDMI memory access surface.
pub trait Arm7tdmiMemory {
    fn load_data_byte_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.load_byte_value(address)
    }

    fn load_data_halfword_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.load_halfword_value(address)
    }

    fn load_data_word_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        self.load_word_value(address)
    }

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

    fn store_data_byte_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store_byte_value(address, value)
    }

    fn store_halfword_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store(address, Arm7tdmiMemoryAccessWidth::Halfword, value)
    }

    fn store_data_halfword_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store_halfword_value(address, value)
    }

    fn store_word_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store(address, Arm7tdmiMemoryAccessWidth::Word, value)
    }

    fn store_data_word_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store_word_value(address, value)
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
