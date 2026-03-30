use emulation_gba_loader::GbaProgramLoadReport;
use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate;
use crate::headless_gba_linked_session_applied_joybus_mode_update::HeadlessGbaLinkedSessionAppliedJoybusModeUpdate;
use crate::headless_gba_linked_session_applied_joybus_packet_update::HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate;
use crate::headless_gba_linked_session_applied_program_update::HeadlessGbaLinkedSessionAppliedProgramUpdate;
use crate::headless_gba_linked_session_cartridge_save_writeback_capture::HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback;
use crate::headless_gba_linked_session_detailed_report_entry_view::HeadlessGbaLinkedSessionDetailedReportEntryView;
use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport, HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport, HeadlessGbaLinkedSessionRunReport,
};
use crate::headless_gba_linked_session_machine_media_snapshot::{HeadlessGbaLinkedSessionFinalMachineMediaView, HeadlessGbaLinkedSessionMachineMediaSnapshot};
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
use crate::headless_gba_linked_session_session_step_timeline_view::HeadlessGbaLinkedSessionSessionStepTimelineView;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionRunOutcome {
    session_id: SessionId,
    attached_console_count: usize,
    initial_machine_media_snapshots: Vec<HeadlessGbaLinkedSessionMachineMediaSnapshot>,
    final_machine_media_snapshots: Vec<HeadlessGbaLinkedSessionMachineMediaSnapshot>,
    machine_cartridge_save_bytes: Vec<Option<Vec<u8>>>,
    applied_program_updates: Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
    captured_cartridge_save_writebacks: Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
    applied_input_updates: Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
    applied_joybus_mode_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
    applied_joybus_host_transfer_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
    applied_joybus_packet_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
    run_report: HeadlessGbaLinkedSessionRunReport,
}

impl HeadlessGbaLinkedSessionRunOutcome {
    pub(crate) fn new(
        session_id: SessionId,
        attached_console_count: usize,
        initial_machine_media_snapshots: Vec<HeadlessGbaLinkedSessionMachineMediaSnapshot>,
        final_machine_media_snapshots: Vec<HeadlessGbaLinkedSessionMachineMediaSnapshot>,
        machine_cartridge_save_bytes: Vec<Option<Vec<u8>>>,
        applied_program_updates: Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
        captured_cartridge_save_writebacks: Vec<HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback>,
        applied_input_updates: Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
        applied_joybus_mode_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
        applied_joybus_host_transfer_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
        applied_joybus_packet_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
        run_report: HeadlessGbaLinkedSessionRunReport,
    ) -> Self {
        Self {
            session_id,
            attached_console_count,
            initial_machine_media_snapshots,
            final_machine_media_snapshots,
            machine_cartridge_save_bytes,
            applied_program_updates,
            captured_cartridge_save_writebacks,
            applied_input_updates,
            applied_joybus_mode_updates,
            applied_joybus_host_transfer_updates,
            applied_joybus_packet_updates,
            run_report,
        }
    }

    pub const fn session_id(&self) -> SessionId {
        self.session_id
    }

    pub const fn attached_console_count(&self) -> usize {
        self.attached_console_count
    }

    pub fn initial_machine_load_report_count(&self) -> usize {
        self.initial_machine_load_reports().count()
    }

    pub fn initial_machine_load_report(
        &self,
        console_index: usize,
    ) -> Option<&GbaProgramLoadReport> {
        self.initial_machine_media(console_index)
            .and_then(HeadlessGbaLinkedSessionMachineMediaSnapshot::machine_load_report)
    }

    pub fn initial_machine_load_reports(&self) -> impl Iterator<Item = (usize, &GbaProgramLoadReport)> + '_ {
        self.initial_machine_media_snapshots
            .iter()
            .enumerate()
            .filter_map(|(console_index, machine_media_snapshot)| {
                machine_media_snapshot
                    .machine_load_report()
                    .map(|machine_load_report| (console_index, machine_load_report))
            })
    }

    pub fn initial_machine_media_provenance(
        &self,
        console_index: usize,
    ) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.initial_machine_media(console_index)
            .and_then(HeadlessGbaLinkedSessionMachineMediaSnapshot::machine_media_provenance)
    }

    pub fn final_machine_media_provenance(
        &self,
        console_index: usize,
    ) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.final_machine_media(console_index)
            .and_then(HeadlessGbaLinkedSessionMachineMediaSnapshot::machine_media_provenance)
    }

    pub fn final_machine_media_views(&self) -> Vec<HeadlessGbaLinkedSessionFinalMachineMediaView<'_>> {
        self.final_machine_media_snapshots
            .iter()
            .enumerate()
            .map(|(console_index, machine_media_snapshot)| HeadlessGbaLinkedSessionFinalMachineMediaView::new(console_index, machine_media_snapshot))
            .collect()
    }

    pub fn initial_machine_cartridge_rom_source_path(
        &self,
        console_index: usize,
    ) -> Option<&str> {
        self.initial_machine_media(console_index)
            .and_then(HeadlessGbaLinkedSessionMachineMediaSnapshot::cartridge_rom_source_path)
    }

    pub fn final_machine_cartridge_rom_source_path(
        &self,
        console_index: usize,
    ) -> Option<&str> {
        self.final_machine_media(console_index)
            .and_then(HeadlessGbaLinkedSessionMachineMediaSnapshot::cartridge_rom_source_path)
    }

    pub fn cartridge_save_bytes(
        &self,
        console_index: usize,
    ) -> Option<&[u8]> {
        self.machine_cartridge_save_bytes
            .get(console_index)
            .and_then(Option::as_deref)
    }

    pub fn applied_program_update_count(&self) -> usize {
        self.applied_program_updates.len()
    }

    pub fn applied_program_updates(&self) -> &[HeadlessGbaLinkedSessionAppliedProgramUpdate] {
        &self.applied_program_updates
    }

    pub fn captured_cartridge_save_writebacks(&self) -> &[HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback] {
        &self.captured_cartridge_save_writebacks
    }

    pub fn applied_input_update_count(&self) -> usize {
        self.applied_input_updates.len()
    }

    pub fn applied_input_updates(&self) -> &[HeadlessGbaLinkedSessionAppliedInputUpdate] {
        &self.applied_input_updates
    }

    pub fn applied_joybus_mode_update_count(&self) -> usize {
        self.applied_joybus_mode_updates.len()
    }

    pub fn applied_joybus_mode_updates(&self) -> &[HeadlessGbaLinkedSessionAppliedJoybusModeUpdate] {
        &self.applied_joybus_mode_updates
    }

    pub fn applied_joybus_host_transfer_update_count(&self) -> usize {
        self.applied_joybus_host_transfer_updates.len()
    }

    pub fn applied_joybus_host_transfer_updates(&self) -> &[HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate] {
        &self.applied_joybus_host_transfer_updates
    }

    pub fn applied_joybus_packet_update_count(&self) -> usize {
        self.applied_joybus_packet_updates.len()
    }

    pub fn applied_joybus_packet_updates(&self) -> &[HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate] {
        &self.applied_joybus_packet_updates
    }

    pub fn blocked_joybus_host_work_reports(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport] {
        self.run_report.blocked_joybus_host_work_reports()
    }

    pub fn pre_run_completed_frame_publication_batch_reports(&self) -> &[HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport] {
        let completed_frame_publication_batch_reports = self.run_report.completed_frame_publication_batch_reports();
        let pre_run_report_count = completed_frame_publication_batch_reports
            .iter()
            .take_while(|completed_frame_publication_batch_report| {
                completed_frame_publication_batch_report
                    .session_step_index()
                    .is_none()
            })
            .count();

        &completed_frame_publication_batch_reports[..pre_run_report_count]
    }

    pub fn completed_frame_publication_batch_reports(&self) -> &[HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport] {
        self.run_report.completed_frame_publication_batch_reports()
    }

    pub fn completed_frame_publication_count(&self) -> usize {
        self.run_report.completed_frame_publication_count()
    }

    pub fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
        self.run_report.completed_frame_publications()
    }

    pub fn first_frame_captured_scanline_count(&self) -> Option<u16> {
        self.run_report
            .completed_frame_publications()
            .first()
            .map(|completed_frame_publication| {
                completed_frame_publication
                    .completed_frame()
                    .visible_frame()
                    .captured_scanline_count()
            })
    }

    pub fn first_frame_index(&self) -> Option<u64> {
        self.run_report
            .completed_frame_publications()
            .first()
            .map(|completed_frame_publication| completed_frame_publication.completed_frame().frame_index().0)
    }

    pub fn last_frame_index(&self) -> Option<u64> {
        self.run_report
            .completed_frame_publications()
            .last()
            .map(|completed_frame_publication| completed_frame_publication.completed_frame().frame_index().0)
    }

    pub const fn session_step_count(&self) -> usize {
        self.run_report.session_step_count()
    }

    pub fn session_step_timeline_views(&self) -> Vec<HeadlessGbaLinkedSessionSessionStepTimelineView<'_>> {
        let completed_frame_publication_batch_reports = self.run_report.completed_frame_publication_batch_reports();
        let mut next_applied_program_update_index = 0;
        let mut next_applied_input_update_index = 0;
        let mut next_applied_joybus_mode_update_index = 0;
        let mut next_applied_joybus_host_transfer_update_index = 0;
        let mut next_applied_joybus_packet_update_index = 0;
        let mut next_blocked_joybus_host_work_report_index = 0;
        let mut next_completed_frame_publication_batch_index = self.pre_run_completed_frame_publication_batch_reports().len();
        let mut session_step_timeline_views = Vec::with_capacity(self.session_step_count());

        for session_step_index in 0..self.session_step_count() {
            let applied_program_update_range_start = next_applied_program_update_index;
            next_applied_program_update_index += self.applied_program_updates[applied_program_update_range_start..]
                .partition_point(|applied_program_update| applied_program_update.session_step_index() == session_step_index);

            let applied_input_update_range_start = next_applied_input_update_index;
            next_applied_input_update_index += self.applied_input_updates[applied_input_update_range_start..]
                .partition_point(|applied_input_update| applied_input_update.session_step_index() == session_step_index);

            let applied_joybus_mode_update_range_start = next_applied_joybus_mode_update_index;
            next_applied_joybus_mode_update_index += self.applied_joybus_mode_updates[applied_joybus_mode_update_range_start..]
                .partition_point(|applied_joybus_mode_update| applied_joybus_mode_update.session_step_index() == session_step_index);

            let applied_joybus_host_transfer_update_range_start = next_applied_joybus_host_transfer_update_index;
            next_applied_joybus_host_transfer_update_index += self.applied_joybus_host_transfer_updates[applied_joybus_host_transfer_update_range_start..]
                .partition_point(|applied_joybus_host_transfer_update| applied_joybus_host_transfer_update.session_step_index() == session_step_index);

            let applied_joybus_packet_update_range_start = next_applied_joybus_packet_update_index;
            next_applied_joybus_packet_update_index += self.applied_joybus_packet_updates[applied_joybus_packet_update_range_start..]
                .partition_point(|applied_joybus_packet_update| applied_joybus_packet_update.session_step_index() == session_step_index);

            let blocked_joybus_host_work_report_range_start = next_blocked_joybus_host_work_report_index;
            next_blocked_joybus_host_work_report_index += self.run_report.blocked_joybus_host_work_reports()[blocked_joybus_host_work_report_range_start..]
                .partition_point(|blocked_joybus_host_work_report| blocked_joybus_host_work_report.session_step_index() == session_step_index);

            let completed_frame_publication_batch_range_start = next_completed_frame_publication_batch_index;
            next_completed_frame_publication_batch_index += completed_frame_publication_batch_reports[completed_frame_publication_batch_range_start..]
                .partition_point(|completed_frame_publication_batch_report| {
                    completed_frame_publication_batch_report.session_step_index() == Some(session_step_index)
                });

            session_step_timeline_views.push(HeadlessGbaLinkedSessionSessionStepTimelineView::new(
                session_step_index,
                &self.applied_program_updates[applied_program_update_range_start..next_applied_program_update_index],
                &self.applied_input_updates[applied_input_update_range_start..next_applied_input_update_index],
                &self.applied_joybus_mode_updates[applied_joybus_mode_update_range_start..next_applied_joybus_mode_update_index],
                &self.applied_joybus_host_transfer_updates[applied_joybus_host_transfer_update_range_start..next_applied_joybus_host_transfer_update_index],
                &self.applied_joybus_packet_updates[applied_joybus_packet_update_range_start..next_applied_joybus_packet_update_index],
                &self.run_report.blocked_joybus_host_work_reports()[blocked_joybus_host_work_report_range_start..next_blocked_joybus_host_work_report_index],
                &completed_frame_publication_batch_reports[completed_frame_publication_batch_range_start..next_completed_frame_publication_batch_index],
            ));
        }

        session_step_timeline_views
    }

    pub fn detailed_report_entry_views(&self) -> Vec<HeadlessGbaLinkedSessionDetailedReportEntryView<'_>> {
        let mut detailed_report_entry_views = Vec::with_capacity(
            self.initial_machine_load_report_count()
                + self.applied_program_update_count()
                + self.applied_input_update_count()
                + self.applied_joybus_mode_update_count()
                + self.applied_joybus_host_transfer_update_count()
                + self.applied_joybus_packet_update_count()
                + self.blocked_joybus_host_work_reports().len()
                + self.completed_frame_publication_batch_reports().len(),
        );

        detailed_report_entry_views.extend(
            self.initial_machine_load_reports()
                .map(
                    |(console_index, machine_load_report)| HeadlessGbaLinkedSessionDetailedReportEntryView::MachineLoadReport {
                        console_index,
                        machine_load_report,
                        machine_media_provenance: self.initial_machine_media_provenance(console_index),
                        cartridge_rom_source_path: self.initial_machine_cartridge_rom_source_path(console_index),
                    },
                ),
        );
        detailed_report_entry_views.extend(
            self.pre_run_completed_frame_publication_batch_reports()
                .iter()
                .map(HeadlessGbaLinkedSessionDetailedReportEntryView::CompletedFramePublicationBatchReport),
        );

        for session_step_timeline_view in self.session_step_timeline_views() {
            detailed_report_entry_views.extend(
                session_step_timeline_view
                    .applied_program_updates()
                    .iter()
                    .map(HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedProgramUpdate),
            );
            detailed_report_entry_views.extend(
                session_step_timeline_view
                    .applied_input_updates()
                    .iter()
                    .map(HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedInputUpdate),
            );
            detailed_report_entry_views.extend(
                session_step_timeline_view
                    .applied_joybus_mode_updates()
                    .iter()
                    .map(HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusModeUpdate),
            );
            detailed_report_entry_views.extend(
                session_step_timeline_view
                    .applied_joybus_host_transfer_updates()
                    .iter()
                    .map(HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusHostTransferUpdate),
            );
            detailed_report_entry_views.extend(
                session_step_timeline_view
                    .applied_joybus_packet_updates()
                    .iter()
                    .map(HeadlessGbaLinkedSessionDetailedReportEntryView::AppliedJoybusPacketUpdate),
            );
            detailed_report_entry_views.extend(
                session_step_timeline_view
                    .blocked_joybus_host_work_reports()
                    .iter()
                    .map(HeadlessGbaLinkedSessionDetailedReportEntryView::BlockedJoybusHostWorkReport),
            );
            detailed_report_entry_views.extend(
                session_step_timeline_view
                    .completed_frame_publication_batch_reports()
                    .iter()
                    .map(HeadlessGbaLinkedSessionDetailedReportEntryView::CompletedFramePublicationBatchReport),
            );
        }

        detailed_report_entry_views
    }

    fn initial_machine_media(
        &self,
        console_index: usize,
    ) -> Option<&HeadlessGbaLinkedSessionMachineMediaSnapshot> {
        self.initial_machine_media_snapshots.get(console_index)
    }

    fn final_machine_media(
        &self,
        console_index: usize,
    ) -> Option<&HeadlessGbaLinkedSessionMachineMediaSnapshot> {
        self.final_machine_media_snapshots.get(console_index)
    }
}

#[cfg(test)]
mod tests {
    use emulation_gba_loader::GbaProgramLoadReport;
    use emulation_gba_machine::GbaMachineBootPath;
    use emulation_session_types::SessionId;

    use super::{HeadlessGbaLinkedSessionDetailedReportEntryView, HeadlessGbaLinkedSessionRunOutcome};
    use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;
    use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;

    #[test]
    fn machine_load_views_do_not_synthesize_driver_provenance_when_none_was_recorded() {
        let run_outcome = HeadlessGbaLinkedSessionRunOutcome::new(
            SessionId(106),
            1,
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
                None,
                None,
            )],
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
                None,
                None,
            )],
            vec![None],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            HeadlessGbaLinkedSessionRunReport::default(),
        );

        assert_eq!(run_outcome.initial_machine_media_provenance(0), None);
        assert_eq!(run_outcome.final_machine_media_provenance(0), None);
        assert_eq!(run_outcome.final_machine_media_views()[0].machine_media_provenance(), None);
        assert_eq!(run_outcome.detailed_report_entry_views().len(), 1);
        assert_eq!(
            run_outcome.detailed_report_entry_views()[0],
            HeadlessGbaLinkedSessionDetailedReportEntryView::MachineLoadReport {
                console_index: 0,
                machine_load_report: run_outcome.initial_machine_load_report(0).unwrap(),
                machine_media_provenance: None,
                cartridge_rom_source_path: None,
            }
        );
    }

    #[test]
    fn run_outcome_exposes_initial_and_final_media_identity_independently() {
        let run_outcome = HeadlessGbaLinkedSessionRunOutcome::new(
            SessionId(107),
            1,
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::new(
                Some(GbaProgramLoadReport::new(GbaMachineBootPath::SkipBios, None, None)),
                Some(crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided),
                Some("C:/roms/initial.gba".to_owned()),
            )],
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default()],
            vec![None],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            HeadlessGbaLinkedSessionRunReport::default(),
        );

        assert_eq!(
            run_outcome.initial_machine_media_provenance(0),
            Some(crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
        );
        assert_eq!(run_outcome.final_machine_media_provenance(0), None);
        assert_eq!(run_outcome.initial_machine_cartridge_rom_source_path(0), Some("C:/roms/initial.gba"));
        assert_eq!(run_outcome.final_machine_cartridge_rom_source_path(0), None);
    }
}
