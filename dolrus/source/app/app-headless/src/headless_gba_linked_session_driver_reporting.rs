mod blocked_joybus_host_work_report;
mod completed_frame_publication_batch_report;
#[cfg(test)]
mod joybus_host_command_wait_report;
mod run_report;
mod step_report;
#[cfg(test)]
mod tests;

#[cfg(test)]
use emulation_session_orchestrator::{GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest, GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand};
use emulation_session_orchestrator::{GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionServicedJoybusHostCommand};

pub(crate) use blocked_joybus_host_work_report::HeadlessGbaLinkedSessionBlockedJoybusHostWorkReport;
pub(crate) use completed_frame_publication_batch_report::HeadlessGbaLinkedSessionCompletedFramePublicationBatchReport;
#[cfg(test)]
pub(crate) use joybus_host_command_wait_report::HeadlessGbaLinkedSessionJoybusHostCommandWaitReport;
pub(crate) use run_report::HeadlessGbaLinkedSessionRunReport;
pub(crate) use step_report::HeadlessGbaLinkedSessionStepReport;

pub(crate) type HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest = GbaLinkedSessionJoybusHostCommandRequest;
#[cfg(test)]
pub(crate) type HeadlessGbaLinkedSessionGameBoyPlayerBlockedJoybusHostCommandRequest = GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest;
#[cfg(test)]
pub(crate) type HeadlessGbaLinkedSessionGameBoyPlayerServicedJoybusCommand = GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand;
pub(crate) type HeadlessGbaLinkedSessionServicedJoybusCommand = GbaLinkedSessionServicedJoybusHostCommand;
