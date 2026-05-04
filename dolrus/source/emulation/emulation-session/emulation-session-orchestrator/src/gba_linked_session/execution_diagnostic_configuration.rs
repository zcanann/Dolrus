use common_errors::DolrusError;

use super::GbaLinkedSession;
use emulation_gba_machine::{GbaMachineArm7tdmiRomBlockWarmupCandidate, GbaMachineArm7tdmiSharedRomBlockCache, GbaMachineArm7tdmiSharedRomDecodeCache};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaLinkedSessionArm7tdmiRomBlockWarmupOutcome {
    success_count: usize,
    memory_tail_success_count: usize,
}

impl GbaLinkedSessionArm7tdmiRomBlockWarmupOutcome {
    pub const fn success_count(self) -> usize {
        self.success_count
    }

    pub const fn memory_tail_success_count(self) -> usize {
        self.memory_tail_success_count
    }

    fn record_candidate_success(
        &mut self,
        candidate: GbaMachineArm7tdmiRomBlockWarmupCandidate,
    ) {
        self.success_count = self.success_count.saturating_add(1);
        if candidate.starts_at_memory_effect() {
            self.memory_tail_success_count = self.memory_tail_success_count.saturating_add(1);
        }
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
        let mut outcome = GbaLinkedSessionArm7tdmiRomBlockWarmupOutcome::default();
        for machine_index in 0..self.machines.len() {
            let machine = self.machine_mut(machine_index)?;
            for candidate in candidates.iter().copied() {
                if machine.warm_arm7tdmi_rom_block_cache_for_execution_candidate(candidate)? {
                    outcome.record_candidate_success(candidate);
                }
            }
        }

        Ok(outcome)
    }
}
