use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum GbaLinkedSessionSerialStepPlan {
    None,
    Multiplayer {
        prepared_serial_port_states: Vec<GbaSerialPortState>,
    },
    Normal {
        prepared_serial_port_states: Vec<GbaSerialPortState>,
        transfer_mode: GbaSerialMode,
        propagated_primary_transfer_start: bool,
    },
}
