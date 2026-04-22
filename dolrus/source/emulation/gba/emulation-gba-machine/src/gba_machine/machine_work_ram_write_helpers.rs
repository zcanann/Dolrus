use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

use super::{GbaMachine, arm7tdmi_execution_diagnostics::GbaMachineArm7tdmiMachineWorkRamWriteContext};

impl GbaMachine {
    pub(super) fn store_machine_work_ram_value(
        &mut self,
        machine_write_context: GbaMachineArm7tdmiMachineWorkRamWriteContext,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.memory_map.store(address, access_width, value)?;
        self.arm7tdmi_decode_cache
            .invalidate_work_ram_write(address, access_width);
        self.invalidate_arm7tdmi_work_ram_block_store_write(address, access_width);
        self.arm7tdmi_execution_diagnostics
            .record_machine_work_ram_write(machine_write_context, access_width, address, value);
        Ok(())
    }
}
