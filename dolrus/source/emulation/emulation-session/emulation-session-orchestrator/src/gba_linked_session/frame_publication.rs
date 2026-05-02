use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineStepOutcome;

use crate::{GbaLinkedSessionCompletedFrameEvent, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionMachineVec};

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub(super) fn collect_completed_frame_events_into(
        completed_frame_publications: &[GbaLinkedSessionCompletedFramePublication],
        completed_frame_events: &mut GbaLinkedSessionMachineVec<GbaLinkedSessionCompletedFrameEvent>,
    ) {
        for completed_frame_publication in completed_frame_publications {
            completed_frame_events.push(GbaLinkedSessionCompletedFrameEvent::new(
                completed_frame_publication.console_handle(),
                completed_frame_publication.completed_frame_handoff_count(),
                completed_frame_publication.completed_frame().frame_index(),
            ));
        }
    }

    pub(super) fn collect_completed_frame_publications_into(
        &self,
        machine_step_outcomes: &[GbaMachineStepOutcome],
        completed_frame_publications: &mut GbaLinkedSessionMachineVec<GbaLinkedSessionCompletedFramePublication>,
    ) -> Result<(), DolrusError> {
        for (machine_index, machine_step_outcome) in machine_step_outcomes.iter().enumerate() {
            if machine_step_outcome.completed_frame_handoff_count() == 0 {
                continue;
            }

            let latest_completed_frame_index = machine_step_outcome
                .latest_completed_frame_index()
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba linked session machine {machine_index} reported completed frame handoffs without exposing the latest completed frame index"
                    ))
                })?;
            let completed_frame = self.machines[machine_index]
                .completed_frame()
                .cloned()
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba linked session machine {machine_index} reported completed frame handoffs without publishing a retained completed frame snapshot"
                    ))
                })?;
            if completed_frame.frame_index() != latest_completed_frame_index {
                return Err(DolrusError::new(format!(
                    "gba linked session machine {machine_index} retained completed frame index {:?}, but the machine step outcome reported {:?}",
                    completed_frame.frame_index(),
                    latest_completed_frame_index
                )));
            }

            completed_frame_publications.push(GbaLinkedSessionCompletedFramePublication::new(
                self.topology_summary.console_handles()[machine_index],
                machine_step_outcome.completed_frame_handoff_count(),
                completed_frame,
            ));
        }

        Ok(())
    }
}
