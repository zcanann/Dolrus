use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineStepOutcome;

use crate::{GbaLinkedSessionCompletedFrameEvent, GbaLinkedSessionCompletedFramePublication};

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub(super) fn collect_completed_frame_events(
        completed_frame_publications: &[GbaLinkedSessionCompletedFramePublication]
    ) -> Vec<GbaLinkedSessionCompletedFrameEvent> {
        completed_frame_publications
            .iter()
            .map(|completed_frame_publication| {
                GbaLinkedSessionCompletedFrameEvent::new(
                    completed_frame_publication.console_handle(),
                    completed_frame_publication.completed_frame_handoff_count(),
                    completed_frame_publication.completed_frame().frame_index(),
                )
            })
            .collect()
    }

    pub(super) fn collect_completed_frame_publications(
        &self,
        machine_step_outcomes: &[GbaMachineStepOutcome],
    ) -> Result<Vec<GbaLinkedSessionCompletedFramePublication>, DolrusError> {
        machine_step_outcomes
            .iter()
            .enumerate()
            .filter(|(_, machine_step_outcome)| {
                machine_step_outcome.completed_frame_handoff_count() != 0
            })
            .map(|(machine_index, machine_step_outcome)| {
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

                Ok(GbaLinkedSessionCompletedFramePublication::new(
                    self.topology_summary.console_handles()[machine_index],
                    machine_step_outcome.completed_frame_handoff_count(),
                    completed_frame,
                ))
            })
            .collect()
    }
}
