use common_errors::DolrusError;

use crate::Arm7tdmiMemoryAccessWidth;

/// Describes the CPU-visible ARM7TDMI memory access surface.
pub trait Arm7tdmiMemory {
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
