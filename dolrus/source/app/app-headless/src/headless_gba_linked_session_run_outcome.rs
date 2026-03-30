use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse};
use emulation_gba_loader::GbaProgramLoadReport;
use emulation_session_orchestrator::GbaLinkedSessionCompletedFramePublication;
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport, HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport, HeadlessGbaLinkedSessionRunReport,
};
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionAppliedProgramLoadUpdate {
    session_step_index: usize,
    console_index: usize,
    machine_load_report: GbaProgramLoadReport,
    machine_media_provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
    cartridge_rom_source_path: Option<String>,
}

impl HeadlessGbaLinkedSessionAppliedProgramLoadUpdate {
    pub fn new(
        session_step_index: usize,
        console_index: usize,
        machine_load_report: GbaProgramLoadReport,
        machine_media_provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
        cartridge_rom_source_path: Option<String>,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
            machine_load_report,
            machine_media_provenance,
            cartridge_rom_source_path,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn machine_load_report(&self) -> &GbaProgramLoadReport {
        &self.machine_load_report
    }

    pub const fn machine_media_provenance(&self) -> HeadlessGbaLinkedSessionProgramMediaProvenance {
        self.machine_media_provenance
    }

    pub fn cartridge_rom_source_path(&self) -> Option<&str> {
        self.cartridge_rom_source_path.as_deref()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionAppliedProgramClearUpdate {
    session_step_index: usize,
    console_index: usize,
}

impl HeadlessGbaLinkedSessionAppliedProgramClearUpdate {
    pub const fn new(
        session_step_index: usize,
        console_index: usize,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionAppliedProgramUpdate {
    Load(HeadlessGbaLinkedSessionAppliedProgramLoadUpdate),
    Clear(HeadlessGbaLinkedSessionAppliedProgramClearUpdate),
}

impl From<HeadlessGbaLinkedSessionAppliedProgramLoadUpdate> for HeadlessGbaLinkedSessionAppliedProgramUpdate {
    fn from(applied_program_load_update: HeadlessGbaLinkedSessionAppliedProgramLoadUpdate) -> Self {
        Self::Load(applied_program_load_update)
    }
}

impl From<HeadlessGbaLinkedSessionAppliedProgramClearUpdate> for HeadlessGbaLinkedSessionAppliedProgramUpdate {
    fn from(applied_program_clear_update: HeadlessGbaLinkedSessionAppliedProgramClearUpdate) -> Self {
        Self::Clear(applied_program_clear_update)
    }
}

impl HeadlessGbaLinkedSessionAppliedProgramUpdate {
    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::Load(applied_program_load_update) => applied_program_load_update.session_step_index(),
            Self::Clear(applied_program_clear_update) => applied_program_clear_update.session_step_index(),
        }
    }

    pub const fn console_index(&self) -> usize {
        match self {
            Self::Load(applied_program_load_update) => applied_program_load_update.console_index(),
            Self::Clear(applied_program_clear_update) => applied_program_clear_update.console_index(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionAppliedInputUpdate {
    session_step_index: usize,
    console_index: usize,
    pressed_keys_mask: u16,
    keypad_irq_requested: bool,
}

impl HeadlessGbaLinkedSessionAppliedInputUpdate {
    pub const fn new(
        session_step_index: usize,
        console_index: usize,
        pressed_keys_mask: u16,
        keypad_irq_requested: bool,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
            pressed_keys_mask,
            keypad_irq_requested,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn pressed_keys_mask(&self) -> u16 {
        self.pressed_keys_mask
    }

    pub const fn keypad_irq_requested(&self) -> bool {
        self.keypad_irq_requested
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate {
    session_step_index: usize,
    console_index: usize,
    joybus_control: u16,
    joybus_status: u16,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate {
    pub const fn new(
        session_step_index: usize,
        console_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
            joybus_control,
            joybus_status,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn joybus_control(&self) -> u16 {
        self.joybus_control
    }

    pub const fn joybus_status(&self) -> u16 {
        self.joybus_status
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionAppliedJoybusModeUpdate {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate> for HeadlessGbaLinkedSessionAppliedJoybusModeUpdate {
    fn from(applied_joybus_mode_update: HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate) -> Self {
        Self::GameBoyPlayer(applied_joybus_mode_update)
    }
}

impl HeadlessGbaLinkedSessionAppliedJoybusModeUpdate {
    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_mode_update) => applied_joybus_mode_update.session_step_index(),
        }
    }

    pub const fn console_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_mode_update) => applied_joybus_mode_update.console_index(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate {
    session_step_index: usize,
    console_index: usize,
    joybus_control: u16,
    joybus_status: u16,
    joybus_transmit_data: u32,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate {
    pub const fn new(
        session_step_index: usize,
        console_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
            joybus_control,
            joybus_status,
            joybus_transmit_data,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn joybus_control(&self) -> u16 {
        self.joybus_control
    }

    pub const fn joybus_status(&self) -> u16 {
        self.joybus_status
    }

    pub const fn joybus_transmit_data(&self) -> u32 {
        self.joybus_transmit_data
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate> for HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate {
    fn from(applied_joybus_host_transfer_update: HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate) -> Self {
        Self::GameBoyPlayer(applied_joybus_host_transfer_update)
    }
}

impl HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate {
    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_host_transfer_update) => applied_joybus_host_transfer_update.session_step_index(),
        }
    }

    pub const fn console_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_host_transfer_update) => applied_joybus_host_transfer_update.console_index(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate {
    command: GbaGameBoyPlayerJoybusCommand,
    console_index: usize,
    response: GbaGameBoyPlayerJoybusResponse,
    session_step_index: usize,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate {
    pub const fn new(
        session_step_index: usize,
        console_index: usize,
        command: GbaGameBoyPlayerJoybusCommand,
        response: GbaGameBoyPlayerJoybusResponse,
    ) -> Self {
        Self {
            command,
            console_index,
            response,
            session_step_index,
        }
    }

    pub const fn command(&self) -> GbaGameBoyPlayerJoybusCommand {
        self.command
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn response(&self) -> GbaGameBoyPlayerJoybusResponse {
        self.response
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate> for HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate {
    fn from(applied_joybus_packet_update: HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusPacketUpdate) -> Self {
        Self::GameBoyPlayer(applied_joybus_packet_update)
    }
}

impl HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate {
    pub const fn console_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_packet_update) => applied_joybus_packet_update.console_index(),
        }
    }

    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_packet_update) => applied_joybus_packet_update.session_step_index(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionSessionStepTimelineView<'a> {
    applied_program_updates: &'a [HeadlessGbaLinkedSessionAppliedProgramUpdate],
    applied_input_updates: &'a [HeadlessGbaLinkedSessionAppliedInputUpdate],
    applied_joybus_mode_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusModeUpdate],
    applied_joybus_host_transfer_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate],
    applied_joybus_packet_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate],
    blocked_joybus_host_work_reports: &'a [HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport],
    completed_frame_publication_batch_reports: &'a [HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport],
    session_step_index: usize,
}

impl<'a> HeadlessGbaLinkedSessionSessionStepTimelineView<'a> {
    pub(crate) const fn new(
        session_step_index: usize,
        applied_program_updates: &'a [HeadlessGbaLinkedSessionAppliedProgramUpdate],
        applied_input_updates: &'a [HeadlessGbaLinkedSessionAppliedInputUpdate],
        applied_joybus_mode_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusModeUpdate],
        applied_joybus_host_transfer_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate],
        applied_joybus_packet_updates: &'a [HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate],
        blocked_joybus_host_work_reports: &'a [HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport],
        completed_frame_publication_batch_reports: &'a [HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport],
    ) -> Self {
        Self {
            applied_program_updates,
            applied_input_updates,
            applied_joybus_mode_updates,
            applied_joybus_host_transfer_updates,
            applied_joybus_packet_updates,
            blocked_joybus_host_work_reports,
            completed_frame_publication_batch_reports,
            session_step_index,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub fn applied_program_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedProgramUpdate] {
        self.applied_program_updates
    }

    pub fn applied_input_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedInputUpdate] {
        self.applied_input_updates
    }

    pub fn applied_joybus_mode_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedJoybusModeUpdate] {
        self.applied_joybus_mode_updates
    }

    pub fn applied_joybus_host_transfer_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate] {
        self.applied_joybus_host_transfer_updates
    }

    pub fn applied_joybus_packet_updates(&self) -> &'a [HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate] {
        self.applied_joybus_packet_updates
    }

    pub fn blocked_joybus_host_work_reports(&self) -> &'a [HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport] {
        self.blocked_joybus_host_work_reports
    }

    pub fn completed_frame_publication_batch_reports(&self) -> &'a [HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport] {
        self.completed_frame_publication_batch_reports
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionDetailedReportEntryView<'a> {
    MachineLoadReport {
        console_index: usize,
        machine_load_report: &'a GbaProgramLoadReport,
        machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
        cartridge_rom_source_path: Option<&'a str>,
    },
    AppliedProgramUpdate(&'a HeadlessGbaLinkedSessionAppliedProgramUpdate),
    AppliedInputUpdate(&'a HeadlessGbaLinkedSessionAppliedInputUpdate),
    AppliedJoybusModeUpdate(&'a HeadlessGbaLinkedSessionAppliedJoybusModeUpdate),
    AppliedJoybusHostTransferUpdate(&'a HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate),
    AppliedJoybusPacketUpdate(&'a HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate),
    BlockedJoybusHostWorkReport(&'a HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport),
    CompletedFramePublicationBatchReport(&'a HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionFinalMachineMediaView<'a> {
    console_index: usize,
    machine_load_report: Option<&'a GbaProgramLoadReport>,
    machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
    cartridge_rom_source_path: Option<&'a str>,
}

impl<'a> HeadlessGbaLinkedSessionFinalMachineMediaView<'a> {
    pub(crate) const fn new(
        console_index: usize,
        machine_load_report: Option<&'a GbaProgramLoadReport>,
        machine_media_provenance: Option<HeadlessGbaLinkedSessionProgramMediaProvenance>,
        cartridge_rom_source_path: Option<&'a str>,
    ) -> Self {
        Self {
            console_index,
            machine_load_report,
            machine_media_provenance,
            cartridge_rom_source_path,
        }
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn machine_load_report(&self) -> Option<&'a GbaProgramLoadReport> {
        self.machine_load_report
    }

    pub const fn machine_media_provenance(&self) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.machine_media_provenance
    }

    pub const fn cartridge_rom_source_path(&self) -> Option<&'a str> {
        self.cartridge_rom_source_path
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionRunOutcome {
    session_id: SessionId,
    attached_console_count: usize,
    initial_machine_load_reports: Vec<Option<GbaProgramLoadReport>>,
    initial_machine_media_provenances: Vec<Option<HeadlessGbaLinkedSessionProgramMediaProvenance>>,
    initial_machine_cartridge_rom_source_paths: Vec<Option<String>>,
    final_machine_load_reports: Vec<Option<GbaProgramLoadReport>>,
    final_machine_media_provenances: Vec<Option<HeadlessGbaLinkedSessionProgramMediaProvenance>>,
    final_machine_cartridge_rom_source_paths: Vec<Option<String>>,
    machine_cartridge_save_bytes: Vec<Option<Vec<u8>>>,
    applied_program_updates: Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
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
        initial_machine_load_reports: Vec<Option<GbaProgramLoadReport>>,
        initial_machine_media_provenances: Vec<Option<HeadlessGbaLinkedSessionProgramMediaProvenance>>,
        initial_machine_cartridge_rom_source_paths: Vec<Option<String>>,
        final_machine_load_reports: Vec<Option<GbaProgramLoadReport>>,
        final_machine_media_provenances: Vec<Option<HeadlessGbaLinkedSessionProgramMediaProvenance>>,
        final_machine_cartridge_rom_source_paths: Vec<Option<String>>,
        machine_cartridge_save_bytes: Vec<Option<Vec<u8>>>,
        applied_program_updates: Vec<HeadlessGbaLinkedSessionAppliedProgramUpdate>,
        applied_input_updates: Vec<HeadlessGbaLinkedSessionAppliedInputUpdate>,
        applied_joybus_mode_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusModeUpdate>,
        applied_joybus_host_transfer_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate>,
        applied_joybus_packet_updates: Vec<HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate>,
        run_report: HeadlessGbaLinkedSessionRunReport,
    ) -> Self {
        Self {
            session_id,
            attached_console_count,
            initial_machine_load_reports,
            initial_machine_media_provenances,
            initial_machine_cartridge_rom_source_paths,
            final_machine_load_reports,
            final_machine_media_provenances,
            final_machine_cartridge_rom_source_paths,
            machine_cartridge_save_bytes,
            applied_program_updates,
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

    pub fn machine_load_report_count(&self) -> usize {
        self.initial_machine_load_reports.iter().flatten().count()
    }

    pub fn machine_load_report(
        &self,
        console_index: usize,
    ) -> Option<&GbaProgramLoadReport> {
        self.initial_machine_load_reports
            .get(console_index)
            .and_then(Option::as_ref)
    }

    pub fn machine_load_reports(&self) -> impl Iterator<Item = (usize, &GbaProgramLoadReport)> + '_ {
        self.initial_machine_load_reports
            .iter()
            .enumerate()
            .filter_map(|(console_index, machine_load_report)| {
                machine_load_report
                    .as_ref()
                    .map(|machine_load_report| (console_index, machine_load_report))
            })
    }

    pub fn initial_machine_media_provenance(
        &self,
        console_index: usize,
    ) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.initial_machine_media_provenances
            .get(console_index)
            .copied()
            .flatten()
    }

    pub fn final_machine_media_provenance(
        &self,
        console_index: usize,
    ) -> Option<HeadlessGbaLinkedSessionProgramMediaProvenance> {
        self.final_machine_media_provenances
            .get(console_index)
            .copied()
            .flatten()
    }

    pub fn final_machine_media_views(&self) -> Vec<HeadlessGbaLinkedSessionFinalMachineMediaView<'_>> {
        (0..self.attached_console_count)
            .map(|console_index| {
                HeadlessGbaLinkedSessionFinalMachineMediaView::new(
                    console_index,
                    self.final_machine_load_report(console_index),
                    self.final_machine_media_provenance(console_index),
                    self.final_machine_cartridge_rom_source_path(console_index),
                )
            })
            .collect()
    }

    pub fn initial_machine_cartridge_rom_source_path(
        &self,
        console_index: usize,
    ) -> Option<&str> {
        self.initial_machine_cartridge_rom_source_paths
            .get(console_index)
            .and_then(Option::as_deref)
    }

    fn final_machine_load_report(
        &self,
        console_index: usize,
    ) -> Option<&GbaProgramLoadReport> {
        self.final_machine_load_reports
            .get(console_index)
            .and_then(Option::as_ref)
    }

    pub fn final_machine_cartridge_rom_source_path(
        &self,
        console_index: usize,
    ) -> Option<&str> {
        self.final_machine_cartridge_rom_source_paths
            .get(console_index)
            .and_then(Option::as_deref)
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
            self.machine_load_report_count()
                + self.applied_program_update_count()
                + self.applied_input_update_count()
                + self.applied_joybus_mode_update_count()
                + self.applied_joybus_host_transfer_update_count()
                + self.applied_joybus_packet_update_count()
                + self.blocked_joybus_host_work_reports().len()
                + self.completed_frame_publication_batch_reports().len(),
        );

        detailed_report_entry_views.extend(
            self.machine_load_reports().map(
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
}

#[cfg(test)]
mod tests {
    use emulation_gba_loader::GbaProgramLoadReport;
    use emulation_gba_machine::GbaMachineBootPath;
    use emulation_session_types::SessionId;

    use super::{HeadlessGbaLinkedSessionDetailedReportEntryView, HeadlessGbaLinkedSessionRunOutcome};
    use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionRunReport;

    #[test]
    fn machine_load_views_do_not_synthesize_driver_provenance_when_none_was_recorded() {
        let run_outcome = HeadlessGbaLinkedSessionRunOutcome::new(
            SessionId(106),
            1,
            vec![Some(GbaProgramLoadReport::new(
                GbaMachineBootPath::SkipBios,
                None,
                None,
            ))],
            vec![None],
            vec![None],
            vec![Some(GbaProgramLoadReport::new(
                GbaMachineBootPath::SkipBios,
                None,
                None,
            ))],
            vec![None],
            vec![None],
            vec![None],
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
                machine_load_report: run_outcome.machine_load_report(0).unwrap(),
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
            vec![Some(GbaProgramLoadReport::new(
                GbaMachineBootPath::SkipBios,
                None,
                None,
            ))],
            vec![Some(
                crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance::OwnerProvided,
            )],
            vec![Some("C:/roms/initial.gba".to_owned())],
            vec![None],
            vec![None],
            vec![None],
            vec![None],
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
