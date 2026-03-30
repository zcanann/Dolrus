use emulation_gba_loader::GbaProgramLoadReport;

use crate::headless_gba_linked_session_applied_input_update::HeadlessGbaLinkedSessionAppliedInputUpdate;
use crate::headless_gba_linked_session_applied_joybus_host_transfer_update::HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate;
use crate::headless_gba_linked_session_applied_joybus_mode_update::HeadlessGbaLinkedSessionAppliedJoybusModeUpdate;
use crate::headless_gba_linked_session_applied_joybus_packet_update::HeadlessGbaLinkedSessionAppliedJoybusPacketUpdate;
use crate::headless_gba_linked_session_applied_program_update::HeadlessGbaLinkedSessionAppliedProgramUpdate;
use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport, HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport,
};
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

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
