use common_errors::DolrusError;

use super::GbaLinkedSession;
use emulation_gba_machine::{
    GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport,
    GbaMachineArm7tdmiSharedRomBlockCache, GbaMachineArm7tdmiSharedRomDecodeCache,
};
use rayon::prelude::*;
use std::sync::Arc;

const PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT: usize = 2;
const PARALLEL_STATIC_PREPARED_PAYLOAD_BUILD_MIN_BATCH_COUNT: usize = 2;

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
        self.import_static_arm7tdmi_bulk_memory_plan_batches_for_all_machines(std::iter::once(plan_imports))
    }

    pub fn import_static_arm7tdmi_bulk_memory_plan_batches_for_all_machines<'a>(
        &mut self,
        plan_import_batches: impl IntoIterator<Item = &'a [GbaMachineArm7tdmiBulkMemoryPlanImport]>,
    ) -> Result<(), DolrusError> {
        let plan_import_batches: Vec<_> = plan_import_batches
            .into_iter()
            .filter(|plan_imports| !plan_imports.is_empty())
            .collect();
        if plan_import_batches.is_empty() {
            return Ok(());
        }
        if self.machines.len() >= PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT {
            self.machines
                .par_iter_mut()
                .for_each(|machine| machine.import_static_arm7tdmi_bulk_memory_plan_batches(plan_import_batches.iter().copied()));
        } else {
            for machine in &mut self.machines {
                machine.import_static_arm7tdmi_bulk_memory_plan_batches(plan_import_batches.iter().copied());
            }
        }

        Ok(())
    }

    pub fn publish_static_arm7tdmi_prepared_payloads_for_all_machines(
        &mut self,
        register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    ) -> Result<(), DolrusError> {
        self.publish_static_arm7tdmi_prepared_payload_batches_for_all_machines(std::iter::once((register_entry_imports, block_memory_entry_imports)))
    }

    pub fn publish_static_arm7tdmi_prepared_payload_batches_for_all_machines<'a>(
        &mut self,
        entry_import_batches: impl IntoIterator<
            Item = (
                &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
                &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
            ),
        >,
    ) -> Result<(), DolrusError> {
        let Some(source_machine) = self.machines.first() else {
            return Ok(());
        };
        let entry_import_batches: Vec<_> = entry_import_batches
            .into_iter()
            .filter(|(register_entry_imports, block_memory_entry_imports)| !register_entry_imports.is_empty() || !block_memory_entry_imports.is_empty())
            .collect();
        if entry_import_batches.is_empty() {
            return Ok(());
        }
        let payload_source = source_machine.static_arm7tdmi_prepared_payload_source();
        let payload_imports: Vec<_> = if entry_import_batches.len() >= PARALLEL_STATIC_PREPARED_PAYLOAD_BUILD_MIN_BATCH_COUNT {
            entry_import_batches
                .par_iter()
                .flat_map_iter(|(register_entry_imports, block_memory_entry_imports)| {
                    payload_source.build_non_empty_static_arm7tdmi_prepared_payload_import_batches(register_entry_imports, block_memory_entry_imports)
                })
                .collect()
        } else {
            entry_import_batches
                .iter()
                .flat_map(|(register_entry_imports, block_memory_entry_imports)| {
                    payload_source.build_non_empty_static_arm7tdmi_prepared_payload_import_batches(register_entry_imports, block_memory_entry_imports)
                })
                .collect()
        };
        if payload_imports.is_empty() {
            return Ok(());
        }
        if self.machines.len() >= PARALLEL_STATIC_IMPORT_MIN_MACHINE_COUNT {
            self.machines
                .par_iter_mut()
                .for_each(|machine| machine.import_static_arm7tdmi_prepared_payload_batches(&payload_imports));
        } else {
            for machine in &mut self.machines {
                machine.import_static_arm7tdmi_prepared_payload_batches(&payload_imports);
            }
        }

        Ok(())
    }
}
