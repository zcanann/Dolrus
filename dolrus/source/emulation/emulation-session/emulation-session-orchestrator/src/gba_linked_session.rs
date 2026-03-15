mod arm7tdmi_execution;
mod construction;
mod frame_publication;
mod keypad;
mod multiplayer_transfer;
mod normal_transfer;
mod serial_state;
mod step;

use emulation_gba_loader::GbaProgramLoadReport;
use emulation_gba_machine::GbaMachine;
use emulation_gba_serial::GbaSerialMode;
use emulation_session_types::SessionTopologySummary;

const GBA_LINKED_MAX_MACHINE_COUNT: usize = 4;
const GBA_MULTIPLAYER_EMPTY_SLOT_VALUE: u16 = 0xFFFF;

#[derive(Debug)]
pub struct GbaLinkedSession {
    machines: Vec<GbaMachine>,
    machine_load_reports: Vec<Option<GbaProgramLoadReport>>,
    tracked_inflight_transfer_mode: Option<GbaSerialMode>,
    topology_summary: SessionTopologySummary,
}
