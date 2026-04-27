use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineStepCollection;

use crate::{
    GbaLinkedSessionMachineStepper, GbaLinkedSessionMachineVec, GbaLinkedSessionStepOutcome, GbaMultiplayerLinkStepOutcome, GbaNormalLinkStepOutcome,
    SerialGbaLinkedSessionMachineStepper,
};

use super::{GbaLinkedSession, GbaLinkedSessionSerialStepPlan};

impl GbaLinkedSession {
    #[deprecated(note = "Prefer step_into(...) to reuse caller-owned outcome storage and avoid owned session step allocation.")]
    #[doc(hidden)]
    pub fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<Box<GbaLinkedSessionStepOutcome>, DolrusError> {
        let mut step_outcome = Box::<GbaLinkedSessionStepOutcome>::default();
        self.step_into(elapsed_cycles, &mut step_outcome)?;
        Ok(step_outcome)
    }

    pub fn step_into(
        &mut self,
        elapsed_cycles: u32,
        step_outcome: &mut GbaLinkedSessionStepOutcome,
    ) -> Result<(), DolrusError> {
        self.step_into_with_collection(elapsed_cycles, step_outcome, GbaMachineStepCollection::Full)
    }

    pub fn step_into_with_collection(
        &mut self,
        elapsed_cycles: u32,
        step_outcome: &mut GbaLinkedSessionStepOutcome,
        step_collection: GbaMachineStepCollection,
    ) -> Result<(), DolrusError> {
        let mut serial_machine_stepper = SerialGbaLinkedSessionMachineStepper;
        self.step_into_with_machine_stepper_and_collection(elapsed_cycles, step_outcome, &mut serial_machine_stepper, step_collection)
    }

    pub fn step_into_with_machine_stepper(
        &mut self,
        elapsed_cycles: u32,
        step_outcome: &mut GbaLinkedSessionStepOutcome,
        machine_stepper: &mut impl GbaLinkedSessionMachineStepper,
    ) -> Result<(), DolrusError> {
        self.step_into_with_machine_stepper_and_collection(elapsed_cycles, step_outcome, machine_stepper, GbaMachineStepCollection::Full)
    }

    pub fn step_into_with_machine_stepper_and_collection(
        &mut self,
        elapsed_cycles: u32,
        step_outcome: &mut GbaLinkedSessionStepOutcome,
        machine_stepper: &mut impl GbaLinkedSessionMachineStepper,
        step_collection: GbaMachineStepCollection,
    ) -> Result<(), DolrusError> {
        step_outcome.reset();

        let serial_port_states = self.collect_serial_port_states()?;
        self.validate_tracked_inflight_transfer_state(&serial_port_states)?;
        self.validate_unsupported_serial_activity(&serial_port_states)?;
        let pending_joybus_host_command_requests = self.collect_pending_joybus_host_command_requests(&serial_port_states);
        if !pending_joybus_host_command_requests.is_empty() {
            step_outcome.clear_machine_step_outcomes();
            step_outcome
                .pending_joybus_host_command_requests_mut()
                .extend(pending_joybus_host_command_requests.iter().cloned());
            return Ok(());
        }
        self.synchronize_serial_mode_compatibility(&serial_port_states)?;
        let synchronized_serial_port_states = self.collect_serial_port_states()?;
        let serial_step_plan = self.prepare_serial_step(&synchronized_serial_port_states)?;
        step_machines_into_outcomes(
            &mut self.machines,
            elapsed_cycles,
            step_outcome.machine_step_outcomes_mut(),
            machine_stepper,
            step_collection,
        )?;
        let completed_frame_publications = self.collect_completed_frame_publications(step_outcome.machine_step_outcomes())?;
        step_outcome
            .completed_frame_publications_mut()
            .extend(completed_frame_publications.iter().cloned());
        let completed_frame_events = Self::collect_completed_frame_events(&completed_frame_publications);
        step_outcome
            .completed_frame_events_mut()
            .extend(completed_frame_events.iter().cloned());

        match serial_step_plan {
            GbaLinkedSessionSerialStepPlan::None => {
                let mut multiplayer_link_step_outcome = GbaMultiplayerLinkStepOutcome::default();
                let mut normal_link_step_outcome = GbaNormalLinkStepOutcome::default();
                self.coordinate_guest_started_serial_transfer_after_machine_step(&mut multiplayer_link_step_outcome, &mut normal_link_step_outcome)?;
                step_outcome.set_multiplayer_link_step_outcome(multiplayer_link_step_outcome);
                step_outcome.set_normal_link_step_outcome(normal_link_step_outcome);
            }
            GbaLinkedSessionSerialStepPlan::Multiplayer { prepared_serial_port_states } => {
                self.validate_prepared_multiplayer_transfer_state(&prepared_serial_port_states)?;
                let multiplayer_link_step_outcome = self.step_multiplayer_link(elapsed_cycles)?;
                if let Some(remaining_cycles_after_completion) = multiplayer_link_step_outcome.completed_transfer_post_event_cycle_count() {
                    for machine_step_outcome in step_outcome.machine_step_outcomes_mut() {
                        machine_step_outcome.record_serial_transfer_ready_post_event_cycle_count(remaining_cycles_after_completion);
                    }
                }
                step_outcome.set_multiplayer_link_step_outcome(multiplayer_link_step_outcome);
            }
            GbaLinkedSessionSerialStepPlan::Normal {
                prepared_serial_port_states,
                transfer_mode,
                propagated_primary_transfer_start,
            } => {
                let mut normal_link_step_outcome = GbaNormalLinkStepOutcome::default();
                self.normalize_prepared_normal_transfer_progress_after_machine_step(&prepared_serial_port_states, elapsed_cycles)?;
                self.validate_prepared_normal_transfer_state(transfer_mode, &prepared_serial_port_states, step_outcome.machine_step_outcomes())?;
                if propagated_primary_transfer_start {
                    normal_link_step_outcome.record_propagated_primary_transfer_start();
                }
                if let Some(remaining_cycles_after_completion) = self.complete_ready_normal_transfer(transfer_mode, step_outcome.machine_step_outcomes())? {
                    normal_link_step_outcome.record_completed_transfer(transfer_mode, remaining_cycles_after_completion);
                }
                step_outcome.set_normal_link_step_outcome(normal_link_step_outcome);
            }
        }

        self.refresh_tracked_inflight_transfer_mode()?;
        self.refresh_machine_load_reports_for_changed_media_state()?;

        Ok(())
    }
}

fn step_machines_into_outcomes(
    machines: &mut [emulation_gba_machine::GbaMachine],
    elapsed_cycles: u32,
    machine_step_outcomes: &mut GbaLinkedSessionMachineVec<emulation_gba_machine::GbaMachineStepOutcome>,
    machine_stepper: &mut impl GbaLinkedSessionMachineStepper,
    step_collection: GbaMachineStepCollection,
) -> Result<(), DolrusError> {
    while machine_step_outcomes.len() < machines.len() {
        machine_step_outcomes.push(emulation_gba_machine::GbaMachineStepOutcome::default());
    }
    machine_step_outcomes.truncate(machines.len());

    machine_stepper.step_machines_into_outcomes(machines, elapsed_cycles, machine_step_outcomes.as_mut_slice(), step_collection)?;

    Ok(())
}
