use emulation_gba_loader::GbaProgramLoadReport;
use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate;
use crate::headless_gba_linked_session_applied_joybus_mode_update::HeadlessGbaLinkedSessionAppliedJoybusModeUpdate;
use crate::headless_gba_linked_session_applied_joybus_packet_update::HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate;
use crate::headless_gba_linked_session_applied_program_update::HeadlessGbaLinkedSessionAppliedProgramUpdate;
use crate::headless_gba_linked_session_cartridge_save_writeback_capture::HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback;
use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport, HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport, HeadlessGbaLinkedSessionRunReport,
};
use crate::headless_gba_linked_session_machine_media_snapshot::{HeadlessGbaLinkedSessionFinalMachineMediaView, HeadlessGbaLinkedSessionMachineMediaSnapshot};
use crate::headless_gba_linked_session_owner_step_results::HeadlessGbaLinkedSessionOwnerStepResults;
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;
use crate::headless_gba_linked_session_run_summary_view::HeadlessGbaLinkedSessionRunSummaryView;
use crate::headless_gba_linked_session_session_step_view::HeadlessGbaLinkedSessionSessionStepViewIter;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HeadlessGbaLinkedSessionRunTermination {
    CompletedFrameTargetReached,
    VisibleFrameTargetReached,
    SessionStepTargetReached,
    JoybusHostWorkTargetReached,
    MaxSessionStepCountReached,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HeadlessGbaLinkedSessionLatestJoybusActivity<'a> {
    Mode(&'a HeadlessGbaLinkedSessionAppliedJoybusModeUpdate),
    HostTransfer(&'a HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate),
    Packet(&'a HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate),
}

impl HeadlessGbaLinkedSessionLatestJoybusActivity<'_> {
    pub(crate) const fn session_step_index(&self) -> usize {
        match self {
            Self::Mode(applied_joybus_mode_update) => applied_joybus_mode_update.session_step_index(),
            Self::HostTransfer(applied_joybus_host_transfer_update) => applied_joybus_host_transfer_update.session_step_index(),
            Self::Packet(applied_joybus_packet_update) => applied_joybus_packet_update.session_step_index(),
        }
    }

    const fn activity_priority(&self) -> u8 {
        match self {
            Self::Mode(_) => 0,
            Self::HostTransfer(_) => 1,
            Self::Packet(_) => 2,
        }
    }
}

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
    termination: HeadlessGbaLinkedSessionRunTermination,
}

impl HeadlessGbaLinkedSessionRunOutcome {
    pub(crate) fn new(
        session_id: SessionId,
        attached_console_count: usize,
        initial_machine_media_snapshots: Vec<HeadlessGbaLinkedSessionMachineMediaSnapshot>,
        final_machine_media_snapshots: Vec<HeadlessGbaLinkedSessionMachineMediaSnapshot>,
        machine_cartridge_save_bytes: Vec<Option<Vec<u8>>>,
        owner_step_results: HeadlessGbaLinkedSessionOwnerStepResults,
        run_report: HeadlessGbaLinkedSessionRunReport,
        termination: HeadlessGbaLinkedSessionRunTermination,
    ) -> Self {
        let HeadlessGbaLinkedSessionOwnerStepResults {
            applied_program_updates,
            captured_cartridge_save_writebacks,
            applied_input_updates,
            applied_joybus_mode_updates,
            applied_joybus_host_transfer_updates,
            applied_joybus_packet_updates,
        } = owner_step_results;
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
            termination,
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

    #[cfg(test)]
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

    pub fn final_machine_media_views(&self) -> Vec<HeadlessGbaLinkedSessionFinalMachineMediaView<'_>> {
        self.final_machine_media_snapshots
            .iter()
            .enumerate()
            .map(|(console_index, machine_media_snapshot)| HeadlessGbaLinkedSessionFinalMachineMediaView::new(console_index, machine_media_snapshot))
            .collect()
    }

    pub(crate) fn final_machine_media_snapshot(
        &self,
        console_index: usize,
    ) -> Option<&HeadlessGbaLinkedSessionMachineMediaSnapshot> {
        self.final_machine_media(console_index)
    }

    pub fn initial_machine_cartridge_rom_source_path(
        &self,
        console_index: usize,
    ) -> Option<&str> {
        self.initial_machine_media(console_index)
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

    #[cfg(test)]
    pub fn applied_program_updates(&self) -> &[HeadlessGbaLinkedSessionAppliedProgramUpdate] {
        &self.applied_program_updates
    }

    pub fn captured_cartridge_save_writebacks(&self) -> &[HeadlessGbaLinkedSessionCapturedCartridgeSaveWriteback] {
        &self.captured_cartridge_save_writebacks
    }

    pub fn applied_input_update_count(&self) -> usize {
        self.applied_input_updates.len()
    }

    pub(crate) fn last_applied_input_update(
        &self,
        console_index: usize,
    ) -> Option<&HeadlessGbaLinkedSessionAppliedInputUpdate> {
        self.applied_input_updates
            .iter()
            .rev()
            .find(|applied_input_update| applied_input_update.console_index() == console_index)
    }

    #[cfg(test)]
    pub fn applied_input_updates(&self) -> &[HeadlessGbaLinkedSessionAppliedInputUpdate] {
        &self.applied_input_updates
    }

    pub fn applied_joybus_mode_update_count(&self) -> usize {
        self.applied_joybus_mode_updates.len()
    }

    pub(crate) fn last_applied_joybus_mode_update(
        &self,
        console_index: usize,
    ) -> Option<&HeadlessGbaLinkedSessionAppliedJoybusModeUpdate> {
        self.applied_joybus_mode_updates
            .iter()
            .rev()
            .find(|applied_joybus_mode_update| applied_joybus_mode_update.console_index() == console_index)
    }

    #[cfg(test)]
    pub fn applied_joybus_mode_updates(&self) -> &[HeadlessGbaLinkedSessionAppliedJoybusModeUpdate] {
        &self.applied_joybus_mode_updates
    }

    pub fn applied_joybus_host_transfer_update_count(&self) -> usize {
        self.applied_joybus_host_transfer_updates.len()
    }

    pub(crate) fn last_applied_joybus_host_transfer_update(
        &self,
        console_index: usize,
    ) -> Option<&HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate> {
        self.applied_joybus_host_transfer_updates
            .iter()
            .rev()
            .find(|applied_joybus_host_transfer_update| applied_joybus_host_transfer_update.console_index() == console_index)
    }

    #[cfg(test)]
    pub fn applied_joybus_host_transfer_updates(&self) -> &[HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate] {
        &self.applied_joybus_host_transfer_updates
    }

    pub fn applied_joybus_packet_update_count(&self) -> usize {
        self.applied_joybus_packet_updates.len()
    }

    pub(crate) fn last_applied_joybus_packet_update(
        &self,
        console_index: usize,
    ) -> Option<&HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate> {
        self.applied_joybus_packet_updates
            .iter()
            .rev()
            .find(|applied_joybus_packet_update| applied_joybus_packet_update.console_index() == console_index)
    }

    pub(crate) fn last_applied_joybus_activity(
        &self,
        console_index: usize,
    ) -> Option<HeadlessGbaLinkedSessionLatestJoybusActivity<'_>> {
        let mut latest_joybus_activity = self
            .last_applied_joybus_mode_update(console_index)
            .map(HeadlessGbaLinkedSessionLatestJoybusActivity::Mode);
        update_latest_joybus_activity(
            &mut latest_joybus_activity,
            self.last_applied_joybus_host_transfer_update(console_index)
                .map(HeadlessGbaLinkedSessionLatestJoybusActivity::HostTransfer),
        );
        update_latest_joybus_activity(
            &mut latest_joybus_activity,
            self.last_applied_joybus_packet_update(console_index)
                .map(HeadlessGbaLinkedSessionLatestJoybusActivity::Packet),
        );

        latest_joybus_activity
    }

    #[cfg(test)]
    pub fn applied_joybus_packet_updates(&self) -> &[HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate] {
        &self.applied_joybus_packet_updates
    }

    pub fn blocked_joybus_host_work_reports(&self) -> &[HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport] {
        self.run_report.blocked_joybus_host_work_reports()
    }

    pub fn pre_run_completed_frame_publication_batch_reports(&self) -> &[HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport] {
        let completed_frame_publication_batch_reports = self.run_report.completed_frame_publication_batch_reports();
        let pre_run_report_count = self.pre_run_completed_frame_publication_batch_report_count();

        &completed_frame_publication_batch_reports[..pre_run_report_count]
    }

    #[cfg(test)]
    pub(crate) fn completed_frame_publication_batch_reports(&self) -> &[HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport] {
        self.run_report.completed_frame_publication_batch_reports()
    }

    pub fn completed_frame_publication_count(&self) -> usize {
        self.run_report.completed_frame_publication_count()
    }

    pub(crate) fn completed_frame_publications(&self) -> &[GbaLinkedSessionCompletedFramePublication] {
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

    pub(crate) const fn termination(&self) -> HeadlessGbaLinkedSessionRunTermination {
        self.termination
    }

    pub(crate) fn summary_view(&self) -> HeadlessGbaLinkedSessionRunSummaryView {
        HeadlessGbaLinkedSessionRunSummaryView::from_run_outcome(self)
    }

    pub(crate) fn session_step_views(&self) -> HeadlessGbaLinkedSessionSessionStepViewIter<'_> {
        let completed_frame_publication_batch_reports = self.run_report.completed_frame_publication_batch_reports();
        let pre_run_report_count = self.pre_run_completed_frame_publication_batch_report_count();

        HeadlessGbaLinkedSessionSessionStepViewIter::new(
            self.session_step_count(),
            &self.applied_program_updates,
            &self.applied_input_updates,
            &self.applied_joybus_mode_updates,
            &self.applied_joybus_host_transfer_updates,
            &self.applied_joybus_packet_updates,
            self.run_report.blocked_joybus_host_work_reports(),
            &completed_frame_publication_batch_reports[pre_run_report_count..],
        )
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

    fn pre_run_completed_frame_publication_batch_report_count(&self) -> usize {
        self.run_report
            .completed_frame_publication_batch_reports()
            .iter()
            .take_while(|completed_frame_publication_batch_report| {
                completed_frame_publication_batch_report
                    .session_step_index()
                    .is_none()
            })
            .count()
    }
}

fn update_latest_joybus_activity<'a>(
    latest_joybus_activity: &mut Option<HeadlessGbaLinkedSessionLatestJoybusActivity<'a>>,
    candidate_joybus_activity: Option<HeadlessGbaLinkedSessionLatestJoybusActivity<'a>>,
) {
    let Some(candidate_joybus_activity) = candidate_joybus_activity else {
        return;
    };
    let should_replace_current_activity = latest_joybus_activity.is_none_or(|current_joybus_activity| {
        (candidate_joybus_activity.session_step_index(), candidate_joybus_activity.activity_priority())
            > (current_joybus_activity.session_step_index(), current_joybus_activity.activity_priority())
    });

    if should_replace_current_activity {
        *latest_joybus_activity = Some(candidate_joybus_activity);
    }
}

#[cfg(test)]
mod tests {
    use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
    use emulation_gba_loader::GbaProgramLoadReport;
    use emulation_gba_machine::GbaMachineBootPath;
    use emulation_session_types::SessionId;

    use super::{HeadlessGbaLinkedSessionLatestJoybusActivity, HeadlessGbaLinkedSessionRunOutcome, HeadlessGbaLinkedSessionRunTermination};
    use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
    use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::{
        HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate,
    };
    use crate::headless_gba_linked_session_applied_joybus_mode_update::{
        HeadlessGbaLinkedSessionAppliedJoybusModeUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate,
    };
    use crate::headless_gba_linked_session_applied_joybus_packet_update::{
        HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate, HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate,
    };
    use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;
    use crate::headless_gba_linked_session_machine_media_snapshot::HeadlessGbaLinkedSessionMachineMediaSnapshot;
    use crate::headless_gba_linked_session_owner_step_results::HeadlessGbaLinkedSessionOwnerStepResults;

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
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
            HeadlessGbaLinkedSessionRunReport::default(),
            HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached,
        );

        assert_eq!(run_outcome.initial_machine_media_provenance(0), None);
        assert_eq!(run_outcome.final_machine_media_views()[0].machine_media_provenance(), None);
        assert_eq!(run_outcome.initial_machine_load_report_count(), 1);
        assert_eq!(run_outcome.initial_machine_load_report(0).unwrap().boot_path(), GbaMachineBootPath::SkipBios);
        assert_eq!(run_outcome.initial_machine_cartridge_rom_source_path(0), None);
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
            HeadlessGbaLinkedSessionOwnerStepResults::default(),
            HeadlessGbaLinkedSessionRunReport::default(),
            HeadlessGbaLinkedSessionRunTermination::CompletedFrameTargetReached,
        );

        assert_eq!(
            run_outcome.initial_machine_media_provenance(0),
            Some(crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided)
        );
        assert_eq!(run_outcome.initial_machine_cartridge_rom_source_path(0), Some("C:/roms/initial.gba"));
        assert_eq!(run_outcome.final_machine_media_views()[0].machine_media_provenance(), None);
        assert_eq!(run_outcome.final_machine_media_views()[0].cartridge_rom_source_path(), None);
    }

    #[test]
    fn last_applied_input_update_surfaces_the_latest_console_specific_keypad_state() {
        let run_outcome = HeadlessGbaLinkedSessionRunOutcome::new(
            SessionId(108),
            2,
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default(); 2],
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default(); 2],
            vec![None, None],
            HeadlessGbaLinkedSessionOwnerStepResults {
                applied_input_updates: vec![
                    HeadlessGbaLinkedSessionAppliedInputUpdate::new(0, 0, 0x0001, false),
                    HeadlessGbaLinkedSessionAppliedInputUpdate::new(1, 1, 0x0002, false),
                    HeadlessGbaLinkedSessionAppliedInputUpdate::new(3, 0, 0x0009, true),
                ],
                ..HeadlessGbaLinkedSessionOwnerStepResults::default()
            },
            HeadlessGbaLinkedSessionRunReport::default(),
            HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached,
        );

        assert_eq!(
            run_outcome.last_applied_input_update(0),
            Some(&HeadlessGbaLinkedSessionAppliedInputUpdate::new(3, 0, 0x0009, true))
        );
        assert_eq!(
            run_outcome.last_applied_input_update(1),
            Some(&HeadlessGbaLinkedSessionAppliedInputUpdate::new(1, 1, 0x0002, false))
        );
        assert_eq!(run_outcome.last_applied_input_update(2), None);
    }

    #[test]
    fn last_applied_joybus_activity_prefers_the_newest_console_specific_packet_state() {
        let run_outcome = HeadlessGbaLinkedSessionRunOutcome::new(
            SessionId(109),
            2,
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default(); 2],
            vec![HeadlessGbaLinkedSessionMachineMediaSnapshot::default(); 2],
            vec![None, None],
            HeadlessGbaLinkedSessionOwnerStepResults {
                applied_joybus_mode_updates: vec![
                    HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::from(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate::new(
                        1, 0, 0x0040, 0x0030,
                    )),
                    HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::from(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate::new(
                        5, 1, 0x0000, 0x0008,
                    )),
                ],
                applied_joybus_host_transfer_updates: vec![HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate::from(
                    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate::new(3, 0, 0x0040, 0x0038, 0x1122_3344),
                )],
                applied_joybus_packet_updates: vec![HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::from(
                    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(
                        4,
                        0,
                        GbaGameBoyPlayerJoybusCommand::Transfer,
                        GbaGameBoyPlayerJoybusResponse::TransferData {
                            transmit_data: 0x1122_3344,
                            status: 0x38,
                        },
                    ),
                )],
                ..HeadlessGbaLinkedSessionOwnerStepResults::default()
            },
            HeadlessGbaLinkedSessionRunReport::default(),
            HeadlessGbaLinkedSessionRunTermination::SessionStepTargetReached,
        );

        assert_eq!(
            run_outcome.last_applied_joybus_activity(0),
            Some(HeadlessGbaLinkedSessionLatestJoybusActivity::Packet(
                &HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate::from(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate::new(
                    4,
                    0,
                    GbaGameBoyPlayerJoybusCommand::Transfer,
                    GbaGameBoyPlayerJoybusResponse::TransferData {
                        transmit_data: 0x1122_3344,
                        status: 0x38,
                    },
                ))
            ))
        );
        assert_eq!(
            run_outcome.last_applied_joybus_activity(1),
            Some(HeadlessGbaLinkedSessionLatestJoybusActivity::Mode(
                &HeadlessGbaLinkedSessionAppliedJoybusModeUpdate::from(
                    HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate::new(5, 1, 0x0000, 0x0008,)
                )
            ))
        );
        assert_eq!(run_outcome.last_applied_joybus_activity(2), None);
    }
}
