use common_errors::DolrusError;

use super::GbaLinkedSession;
use emulation_gba_machine::{
    GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport,
    GbaMachineArm7tdmiSharedRomBlockCache, GbaMachineArm7tdmiSharedRomDecodeCache,
};
use rayon::prelude::*;
use std::sync::Arc;

const PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT: usize = 8;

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

    pub fn import_static_arm7tdmi_bulk_memory_plans_for_all_machines(
        &mut self,
        plan_imports: &[GbaMachineArm7tdmiBulkMemoryPlanImport],
    ) -> Result<(), DolrusError> {
        if self.machines.len() >= PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT {
            self.machines
                .par_iter_mut()
                .for_each(|machine| machine.import_static_arm7tdmi_bulk_memory_plans(plan_imports));
        } else {
            for machine in &mut self.machines {
                machine.import_static_arm7tdmi_bulk_memory_plans(plan_imports);
            }
        }

        Ok(())
    }

    pub fn publish_static_arm7tdmi_prepared_payloads_for_all_machines(
        &mut self,
        register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    ) -> Result<(), DolrusError> {
        let Some(source_machine) = self.machines.first() else {
            return Ok(());
        };
        let payload_imports = source_machine.build_static_arm7tdmi_prepared_payload_imports(register_entry_imports, block_memory_entry_imports);
        if self.machines.len() >= PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT {
            self.machines
                .par_iter_mut()
                .for_each(|machine| machine.import_static_arm7tdmi_prepared_payloads(&payload_imports));
        } else {
            for machine in &mut self.machines {
                machine.import_static_arm7tdmi_prepared_payloads(&payload_imports);
            }
        }

        Ok(())
    }
}
