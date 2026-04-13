use common_errors::DolrusError;

use crate::{GbaLinkedSessionStepOutcome, GbaMultiplayerLinkStepOutcome, GbaNormalLinkStepOutcome};

use super::{GbaLinkedSession, GbaLinkedSessionSerialStepPlan};

impl GbaLinkedSession {
    pub fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaLinkedSessionStepOutcome, DolrusError> {
        let serial_port_states = self.collect_serial_port_states()?;
        self.validate_tracked_inflight_transfer_state(&serial_port_states)?;
        self.validate_unsupported_serial_activity(&serial_port_states)?;
        let pending_joybus_host_command_requests = self.collect_pending_joybus_host_command_requests(&serial_port_states);
        if !pending_joybus_host_command_requests.is_empty() {
            return Ok(GbaLinkedSessionStepOutcome::new(
                Vec::new(),
                GbaMultiplayerLinkStepOutcome::default(),
                GbaNormalLinkStepOutcome::default(),
                Vec::new(),
                Vec::new(),
                pending_joybus_host_command_requests,
            ));
        }
        self.synchronize_serial_mode_compatibility(&serial_port_states)?;
        let synchronized_serial_port_states = self.collect_serial_port_states()?;
        let serial_step_plan = self.prepare_serial_step(&synchronized_serial_port_states)?;
        let mut machine_step_outcomes = self
            .machines
            .iter_mut()
            .map(|machine| machine.step(elapsed_cycles))
            .collect::<Result<Vec<_>, _>>()?;
        let completed_frame_publications = self.collect_completed_frame_publications(&machine_step_outcomes)?;
        let completed_frame_events = Self::collect_completed_frame_events(&completed_frame_publications);

        let mut multiplayer_link_step_outcome = GbaMultiplayerLinkStepOutcome::default();
        let mut normal_link_step_outcome = GbaNormalLinkStepOutcome::default();

        match serial_step_plan {
            GbaLinkedSessionSerialStepPlan::None => {
                self.coordinate_guest_started_serial_transfer_after_machine_step(&mut multiplayer_link_step_outcome, &mut normal_link_step_outcome)?;
            }
            GbaLinkedSessionSerialStepPlan::Multiplayer { prepared_serial_port_states } => {
                self.validate_prepared_multiplayer_transfer_state(&prepared_serial_port_states)?;
                multiplayer_link_step_outcome = self.step_multiplayer_link(elapsed_cycles)?;
                if let Some(remaining_cycles_after_completion) = multiplayer_link_step_outcome.completed_transfer_post_event_cycle_count() {
                    for machine_step_outcome in &mut machine_step_outcomes {
                        machine_step_outcome.record_serial_transfer_ready_post_event_cycle_count(remaining_cycles_after_completion);
                    }
                }
            }
            GbaLinkedSessionSerialStepPlan::Normal {
                prepared_serial_port_states,
                transfer_mode,
                propagated_primary_transfer_start,
            } => {
                self.normalize_prepared_normal_transfer_progress_after_machine_step(&prepared_serial_port_states, elapsed_cycles)?;
                self.validate_prepared_normal_transfer_state(transfer_mode, &prepared_serial_port_states, &machine_step_outcomes)?;
                if propagated_primary_transfer_start {
                    normal_link_step_outcome.record_propagated_primary_transfer_start();
                }
                if let Some(remaining_cycles_after_completion) = self.complete_ready_normal_transfer(transfer_mode, &machine_step_outcomes)? {
                    normal_link_step_outcome.record_completed_transfer(transfer_mode, remaining_cycles_after_completion);
                }
            }
        }

        self.refresh_tracked_inflight_transfer_mode()?;
        self.refresh_machine_load_reports_for_changed_media_state()?;

        Ok(GbaLinkedSessionStepOutcome::new(
            machine_step_outcomes,
            multiplayer_link_step_outcome,
            normal_link_step_outcome,
            completed_frame_events,
            completed_frame_publications,
            Vec::new(),
        ))
    }
}
