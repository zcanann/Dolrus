use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineStepOutcome;

use crate::{GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionJoybusHostCommandWaitOutcome, GbaLinkedSessionStepOutcome};

use super::GbaLinkedSession;

const GBA_JOYBUS_HOST_COMMAND_WAIT_ZERO_PROGRESS_STEP_LIMIT: u32 = 1_000_000;

impl GbaLinkedSession {
    pub fn wait_until_pending_joybus_host_command_requests(&mut self) -> Result<GbaLinkedSessionJoybusHostCommandWaitOutcome, DolrusError> {
        self.wait_until_pending_joybus_host_command_requests_with_zero_progress_limit(GBA_JOYBUS_HOST_COMMAND_WAIT_ZERO_PROGRESS_STEP_LIMIT)
    }

    pub fn step_until_pending_joybus_host_command_requests(&mut self) -> Result<Vec<GbaLinkedSessionJoybusHostCommandRequest>, DolrusError> {
        Ok(self
            .wait_until_pending_joybus_host_command_requests()?
            .pending_joybus_host_command_requests()
            .to_vec())
    }

    #[cfg(test)]
    pub(crate) fn step_until_pending_joybus_host_command_requests_with_zero_progress_limit(
        &mut self,
        zero_progress_step_limit: u32,
    ) -> Result<Vec<GbaLinkedSessionJoybusHostCommandRequest>, DolrusError> {
        Ok(self
            .wait_until_pending_joybus_host_command_requests_with_zero_progress_limit(zero_progress_step_limit)?
            .pending_joybus_host_command_requests()
            .to_vec())
    }

    pub(crate) fn wait_until_pending_joybus_host_command_requests_with_zero_progress_limit(
        &mut self,
        zero_progress_step_limit: u32,
    ) -> Result<GbaLinkedSessionJoybusHostCommandWaitOutcome, DolrusError> {
        let pending_joybus_host_command_requests = self.pending_joybus_host_command_requests()?;
        if !pending_joybus_host_command_requests.is_empty() {
            return Ok(GbaLinkedSessionJoybusHostCommandWaitOutcome::new(
                Vec::new(),
                pending_joybus_host_command_requests,
            ));
        }

        let mut consecutive_zero_progress_step_count = 0u32;
        let mut completed_frame_publications = Vec::new();
        loop {
            let step_outcome = self.step(1)?;
            completed_frame_publications.extend(step_outcome.completed_frame_publications().iter().cloned());
            if step_outcome.blocked_on_joybus_host_work() {
                return Ok(GbaLinkedSessionJoybusHostCommandWaitOutcome::new(
                    completed_frame_publications,
                    step_outcome.pending_joybus_host_command_requests().to_vec(),
                ));
            }

            if linked_session_step_outcome_made_progress(&step_outcome) {
                consecutive_zero_progress_step_count = 0;
                continue;
            }

            consecutive_zero_progress_step_count = consecutive_zero_progress_step_count
                .checked_add(1)
                .ok_or_else(|| DolrusError::new("gba linked session JoyBus host-work wait zero-progress step count overflowed"))?;
            if consecutive_zero_progress_step_count > zero_progress_step_limit {
                return Err(DolrusError::new(format!(
                    "gba linked session could not reach pending JoyBus host work because session stepping made no observable progress for {zero_progress_step_limit} one-cycle steps"
                )));
            }
        }
    }
}

fn linked_session_step_outcome_made_progress(step_outcome: &GbaLinkedSessionStepOutcome) -> bool {
    if !step_outcome.completed_frame_events().is_empty() || !step_outcome.completed_frame_publications().is_empty() {
        return true;
    }

    if step_outcome
        .multiplayer_link_step_outcome()
        .completed_transfer()
        || step_outcome
            .multiplayer_link_step_outcome()
            .propagated_master_transfer_start()
        || step_outcome.normal_link_step_outcome().completed_transfer()
        || step_outcome
            .normal_link_step_outcome()
            .propagated_primary_transfer_start()
    {
        return true;
    }

    step_outcome
        .machine_step_outcomes()
        .iter()
        .any(machine_step_outcome_made_progress)
}

fn machine_step_outcome_made_progress(step_outcome: &GbaMachineStepOutcome) -> bool {
    step_outcome.executed_arm7tdmi_instruction_count() != 0
        || step_outcome.completed_frame_handoff_count() != 0
        || step_outcome.hblank_dma_activation_count() != 0
        || step_outcome.serviced_dma_transfer_count() != 0
        || step_outcome.special_dma_activation_count() != 0
        || step_outcome.vblank_dma_activation_count() != 0
        || step_outcome.ppu_step_outcome().frame_start_count() != 0
        || step_outcome.ppu_step_outcome().hblank_start_count() != 0
        || step_outcome.ppu_step_outcome().vblank_entry_count() != 0
        || step_outcome.ppu_step_outcome().vblank_exit_count() != 0
        || step_outcome.ppu_step_outcome().vcounter_match_count() != 0
        || step_outcome.serial_step_outcome().advanced_transfer()
        || step_outcome.serial_step_outcome().transfer_ready_to_finish()
        || step_outcome.timer_step_outcome().any_overflowed()
        || step_outcome.audio_step_outcome().any_dma_refill_requested()
        || !step_outcome
            .audio_step_outcome()
            .produced_stereo_samples()
            .is_empty()
}
