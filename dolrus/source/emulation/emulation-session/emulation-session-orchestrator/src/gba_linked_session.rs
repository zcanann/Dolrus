mod arm7tdmi_bootstrap;
mod cartridge_hardware;
mod construction;
mod execution_diagnostic_configuration;
mod frame_publication;
mod guest_started_transfer_propagation;
mod joybus_host_command_batch;
mod joybus_host_command_wait;
mod keypad;
mod multiplayer_topology_validation;
mod multiplayer_transfer_completion;
mod multiplayer_transfer_start_propagation;
mod multiplayer_transfer_step;
mod normal_transfer;
mod program_loading;
mod secondary_transfer_activation;
mod serial_inflight_transfer_validation;
mod serial_multiplayer_ready_stability;
mod serial_port_state;
mod serial_prepared_multiplayer_validation;
mod serial_prepared_normal_request_validation;
mod serial_prepared_normal_validation;
mod serial_prepared_transfer_ownership;
#[cfg(test)]
mod serial_registers;
mod serial_step_plan;
mod serial_step_preparation;
#[cfg(test)]
mod serial_test_mutations;
mod serial_transfer_alignment;
mod serial_transfer_identity_stability;
mod serial_transfer_request_stability;
mod step;
mod step_window_boundary;

use emulation_gba_loader::GbaProgramLoadReport;
use emulation_gba_machine::GbaMachine;
use emulation_gba_serial::GbaSerialTransferRequest;
use emulation_session_types::SessionTopologySummary;
pub use execution_diagnostic_configuration::GbaLinkedSessionStaticPreparedPayloadPublicationStats;
use serial_step_plan::GbaLinkedSessionSerialStepPlan;

use crate::GbaLinkedSessionMachineVec;

pub(crate) const GBA_LINKED_MAX_MACHINE_COUNT: usize = 4;
const GBA_MULTIPLAYER_EMPTY_SLOT_VALUE: u16 = 0xFFFF;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaTrackedInflightTransfer {
    configured_transfer_cycle_count: u32,
    generation: u64,
    multiplayer_ready: Option<bool>,
    request: GbaSerialTransferRequest,
}

#[derive(Debug)]
pub struct GbaLinkedSession {
    machines: GbaLinkedSessionMachineVec<GbaMachine>,
    machine_load_reports: GbaLinkedSessionMachineVec<Option<GbaProgramLoadReport>>,
    tracked_inflight_transfers: Option<GbaLinkedSessionMachineVec<GbaTrackedInflightTransfer>>,
    topology_summary: SessionTopologySummary,
}
