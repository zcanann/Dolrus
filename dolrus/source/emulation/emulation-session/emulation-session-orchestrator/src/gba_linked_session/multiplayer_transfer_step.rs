use common_errors::DolrusError;
use emulation_gba_serial::GbaSerialTransferRequest;

use crate::GbaMultiplayerLinkStepOutcome;

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub(super) fn step_multiplayer_link(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaMultiplayerLinkStepOutcome, DolrusError> {
        let mut step_outcome = GbaMultiplayerLinkStepOutcome::default();
        if self.propagate_master_multiplayer_transfer_start()? {
            step_outcome.record_propagated_master_transfer_start();
        }
        let completion_post_event_cycle_count = self.multiplayer_completion_post_event_cycle_count(elapsed_cycles)?;

        if elapsed_cycles != 0 {
            for machine in self.machines.iter_mut() {
                machine.advance_serial_transfer_cycles(elapsed_cycles);
            }
        }

        if let Some(remaining_cycles_after_completion) = completion_post_event_cycle_count {
            if self.complete_ready_multiplayer_transfer(remaining_cycles_after_completion)? {
                step_outcome.record_completed_transfer(remaining_cycles_after_completion);
            }
        }

        Ok(step_outcome)
    }

    fn multiplayer_completion_post_event_cycle_count(
        &self,
        elapsed_cycles: u32,
    ) -> Result<Option<u32>, DolrusError> {
        let mut expected_remaining_cycle_count = None;

        for (machine_index, machine) in self.machines.iter().enumerate() {
            let Some(active_transfer) = machine.active_serial_transfer()? else {
                continue;
            };

            match active_transfer {
                GbaSerialTransferRequest::Multiplayer { remaining_cycle_count, .. } => match expected_remaining_cycle_count {
                    Some(expected_remaining_cycle_count) if remaining_cycle_count != expected_remaining_cycle_count => {
                        return Err(DolrusError::new(format!(
                            "gba linked session expected machine {machine_index} to expose multiplayer remaining cycle count {expected_remaining_cycle_count}, but found {remaining_cycle_count}"
                        )));
                    }
                    Some(_) => {}
                    None => expected_remaining_cycle_count = Some(remaining_cycle_count),
                },
                GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
                    return Err(DolrusError::new(
                        "gba linked session cannot coordinate a non-multiplayer transfer through the multiplayer transfer seam",
                    ));
                }
            }
        }

        let Some(remaining_cycle_count) = expected_remaining_cycle_count else {
            return Ok(None);
        };
        if remaining_cycle_count == 0 {
            return Ok(Some(0));
        }
        if elapsed_cycles < remaining_cycle_count {
            return Ok(None);
        }

        Ok(Some(elapsed_cycles - remaining_cycle_count))
    }
}
