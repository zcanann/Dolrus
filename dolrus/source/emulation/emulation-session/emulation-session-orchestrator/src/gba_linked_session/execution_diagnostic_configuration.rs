use common_errors::DolrusError;
use emulation_arm_core::ArmExecutionMode;

use super::GbaLinkedSession;
use emulation_gba_machine::{GbaMachineArm7tdmiSharedRomBlockCache, GbaMachineArm7tdmiSharedRomDecodeCache};
use std::sync::Arc;

impl GbaLinkedSession {
    pub fn set_execution_diagnostics_enabled_for_all_machines(
        &mut self,
        enabled: bool,
    ) -> Result<(), DolrusError> {
        for machine_index in 0..self.machines.len() {
            self.machine_mut(machine_index)?
                .set_execution_diagnostics_enabled(enabled);
        }

        Ok(())
    }

    pub fn set_arm7tdmi_performance_counters_enabled_for_all_machines(
        &mut self,
        enabled: bool,
    ) -> Result<(), DolrusError> {
        for machine_index in 0..self.machines.len() {
            self.machine_mut(machine_index)?
                .set_arm7tdmi_performance_counters_enabled(enabled);
        }

        Ok(())
    }

    pub fn set_shared_arm7tdmi_rom_decode_cache_for_all_machines(
        &mut self,
        shared_rom_decode_cache: Arc<GbaMachineArm7tdmiSharedRomDecodeCache>,
    ) -> Result<(), DolrusError> {
        for machine_index in 0..self.machines.len() {
            self.machine_mut(machine_index)?
                .set_shared_arm7tdmi_rom_decode_cache(Arc::clone(&shared_rom_decode_cache));
        }

        Ok(())
    }

    pub fn set_shared_arm7tdmi_rom_block_cache_for_all_machines(
        &mut self,
        shared_rom_block_cache: Arc<GbaMachineArm7tdmiSharedRomBlockCache>,
    ) -> Result<(), DolrusError> {
        for machine_index in 0..self.machines.len() {
            self.machine_mut(machine_index)?
                .set_shared_arm7tdmi_rom_block_cache(Arc::clone(&shared_rom_block_cache));
        }

        Ok(())
    }

    pub fn warm_arm7tdmi_rom_block_cache_for_all_machines(
        &mut self,
        candidates: &[(u32, ArmExecutionMode)],
    ) -> Result<usize, DolrusError> {
        let mut warmed_count = 0usize;
        for machine_index in 0..self.machines.len() {
            let machine = self.machine_mut(machine_index)?;
            for (instruction_address, execution_mode) in candidates.iter().copied() {
                if machine.warm_arm7tdmi_rom_block_cache_for_execution_address(instruction_address, execution_mode)? {
                    warmed_count = warmed_count.saturating_add(1);
                }
            }
        }

        Ok(warmed_count)
    }
}
