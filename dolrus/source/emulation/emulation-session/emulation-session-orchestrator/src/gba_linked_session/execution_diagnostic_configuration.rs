use common_errors::DolrusError;

use super::GbaLinkedSession;
use emulation_gba_machine::{
    GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport,
    GbaMachineArm7tdmiRomBlockWarmupCandidate, GbaMachineArm7tdmiSharedRomBlockCache, GbaMachineArm7tdmiSharedRomDecodeCache,
    GbaMachineArm7tdmiStaticPreparedEffectBlockTableArtifact,
};
use rayon::prelude::*;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionArm7tdmiRomBlockWarmupOutcome {
    success_count: usize,
    memory_tail_success_count: usize,
    memory_tail_direct_safe_success_count: usize,
    memory_tail_direct_safe_instruction_count: u64,
    memory_tail_direct_safe_max_instruction_count: u16,
}

impl GbaLinkedSessionArm7tdmiRomBlockWarmupOutcome {
    pub const fn success_count(self) -> usize {
        self.success_count
    }

    pub const fn memory_tail_success_count(self) -> usize {
        self.memory_tail_success_count
    }

    pub const fn memory_tail_direct_safe_success_count(self) -> usize {
        self.memory_tail_direct_safe_success_count
    }

    pub const fn memory_tail_direct_safe_instruction_count(self) -> u64 {
        self.memory_tail_direct_safe_instruction_count
    }

    pub const fn memory_tail_direct_safe_max_instruction_count(self) -> u16 {
        self.memory_tail_direct_safe_max_instruction_count
    }

    fn record_candidate_success(
        &mut self,
        candidate: GbaMachineArm7tdmiRomBlockWarmupCandidate,
        direct_safe_memory_plan_run_op_count: u16,
    ) {
        self.success_count = self.success_count.saturating_add(1);
        if candidate.starts_at_memory_effect() {
            self.memory_tail_success_count = self.memory_tail_success_count.saturating_add(1);
            if direct_safe_memory_plan_run_op_count != 0 {
                self.memory_tail_direct_safe_success_count = self.memory_tail_direct_safe_success_count.saturating_add(1);
                self.memory_tail_direct_safe_instruction_count = self
                    .memory_tail_direct_safe_instruction_count
                    .saturating_add(u64::from(direct_safe_memory_plan_run_op_count));
                self.memory_tail_direct_safe_max_instruction_count = self
                    .memory_tail_direct_safe_max_instruction_count
                    .max(direct_safe_memory_plan_run_op_count);
            }
        }
    }

    fn append(
        &mut self,
        other: Self,
    ) {
        self.success_count = self.success_count.saturating_add(other.success_count);
        self.memory_tail_success_count = self
            .memory_tail_success_count
            .saturating_add(other.memory_tail_success_count);
        self.memory_tail_direct_safe_success_count = self
            .memory_tail_direct_safe_success_count
            .saturating_add(other.memory_tail_direct_safe_success_count);
        self.memory_tail_direct_safe_instruction_count = self
            .memory_tail_direct_safe_instruction_count
            .saturating_add(other.memory_tail_direct_safe_instruction_count);
        self.memory_tail_direct_safe_max_instruction_count = self
            .memory_tail_direct_safe_max_instruction_count
            .max(other.memory_tail_direct_safe_max_instruction_count);
    }
}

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
        candidates: &[GbaMachineArm7tdmiRomBlockWarmupCandidate],
    ) -> Result<usize, DolrusError> {
        Ok(self
            .warm_arm7tdmi_rom_block_cache_for_all_machines_with_outcome(candidates)?
            .success_count())
    }

    pub fn warm_arm7tdmi_rom_block_cache_for_all_machines_with_outcome(
        &mut self,
        candidates: &[GbaMachineArm7tdmiRomBlockWarmupCandidate],
    ) -> Result<GbaLinkedSessionArm7tdmiRomBlockWarmupOutcome, DolrusError> {
        let local_outcomes: Vec<_> = self
            .machines
            .par_iter_mut()
            .map(|machine| {
                let mut outcome = GbaLinkedSessionArm7tdmiRomBlockWarmupOutcome::default();
                for candidate in candidates.iter().copied() {
                    let candidate_outcome = machine.warm_arm7tdmi_rom_block_cache_for_execution_candidate_with_outcome(candidate)?;
                    if candidate_outcome.warmed() {
                        outcome.record_candidate_success(candidate, candidate_outcome.direct_safe_memory_plan_run_op_count());
                    }
                }

                Ok(outcome)
            })
            .collect();
        let mut outcome = GbaLinkedSessionArm7tdmiRomBlockWarmupOutcome::default();
        for local_outcome in local_outcomes {
            outcome.append(local_outcome?);
        }

        Ok(outcome)
    }

    pub fn import_static_arm7tdmi_bulk_memory_plans_for_all_machines(
        &mut self,
        plan_imports: &[GbaMachineArm7tdmiBulkMemoryPlanImport],
    ) -> Result<(), DolrusError> {
        self.machines
            .par_iter_mut()
            .for_each(|machine| machine.import_static_arm7tdmi_bulk_memory_plans(plan_imports));

        Ok(())
    }

    pub fn import_static_arm7tdmi_prepared_register_entries_for_all_machines(
        &mut self,
        entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
    ) -> Result<(), DolrusError> {
        let Some((source_machine, target_machines)) = self.machines.split_first_mut() else {
            return Ok(());
        };
        let payload_imports = source_machine.static_arm7tdmi_prepared_register_payload_imports(entry_imports);
        source_machine.import_static_arm7tdmi_prepared_register_payload_entries(&payload_imports);
        let artifact = source_machine.static_arm7tdmi_prepared_effect_block_table_artifact();
        attach_static_arm7tdmi_prepared_effect_block_table_artifact_to_machines(target_machines, &artifact);

        Ok(())
    }

    pub fn import_static_arm7tdmi_prepared_entries_for_all_machines(
        &mut self,
        register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    ) -> Result<(), DolrusError> {
        let Some((source_machine, target_machines)) = self.machines.split_first_mut() else {
            return Ok(());
        };
        let register_payload_imports = source_machine.static_arm7tdmi_prepared_register_payload_imports(register_entry_imports);
        let block_memory_payload_imports = source_machine.static_arm7tdmi_prepared_block_memory_payload_imports(block_memory_entry_imports);
        source_machine.import_static_arm7tdmi_prepared_payload_entries(&register_payload_imports, &block_memory_payload_imports);
        let artifact = source_machine.static_arm7tdmi_prepared_effect_block_table_artifact();
        attach_static_arm7tdmi_prepared_effect_block_table_artifact_to_machines(target_machines, &artifact);

        Ok(())
    }

    pub fn import_static_arm7tdmi_prepared_block_memory_entries_for_all_machines(
        &mut self,
        entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    ) -> Result<(), DolrusError> {
        let Some((source_machine, target_machines)) = self.machines.split_first_mut() else {
            return Ok(());
        };
        let payload_imports = source_machine.static_arm7tdmi_prepared_block_memory_payload_imports(entry_imports);
        source_machine.import_static_arm7tdmi_prepared_block_memory_payload_entries(&payload_imports);
        let artifact = source_machine.static_arm7tdmi_prepared_effect_block_table_artifact();
        attach_static_arm7tdmi_prepared_effect_block_table_artifact_to_machines(target_machines, &artifact);

        Ok(())
    }
}

fn attach_static_arm7tdmi_prepared_effect_block_table_artifact_to_machines(
    machines: &mut [emulation_gba_machine::GbaMachine],
    artifact: &GbaMachineArm7tdmiStaticPreparedEffectBlockTableArtifact,
) {
    machines
        .par_iter_mut()
        .for_each(|machine| machine.attach_static_arm7tdmi_prepared_effect_block_table_artifact(artifact));
}
