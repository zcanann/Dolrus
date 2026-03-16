use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

pub trait GbaDetachedMemory: Arm7tdmiMemory {
    fn store_dma(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
        remaining_transfer_unit_count: u32,
    ) -> Result<(), DolrusError>;
}
