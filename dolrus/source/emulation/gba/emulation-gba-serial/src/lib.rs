mod gba_serial_control;
mod gba_serial_controller;
mod gba_serial_joybus_command;
mod gba_serial_mode;
mod gba_serial_multiplayer_baud_rate;
mod gba_serial_port_state;
mod gba_serial_step_outcome;
mod gba_serial_transfer;
mod gba_serial_transfer_timing;
mod gba_serial_unsupported_activity;

#[cfg(test)]
mod gba_serial_controller_tests;

pub(crate) use gba_serial_control::GbaSerialControl;
pub use gba_serial_controller::GbaSerialController;
pub use gba_serial_joybus_command::{GbaSerialJoybusCommand, GbaSerialJoybusCommandOutcome};
pub use gba_serial_mode::GbaSerialMode;
pub(crate) use gba_serial_multiplayer_baud_rate::GbaSerialMultiplayerBaudRate;
pub use gba_serial_port_state::GbaSerialPortState;
pub use gba_serial_step_outcome::GbaSerialStepOutcome;
pub use gba_serial_transfer::{GbaSerialTransferCompletion, GbaSerialTransferRequest};
pub use gba_serial_transfer_timing::minimum_guest_start_transfer_cycle_count;
pub use gba_serial_unsupported_activity::GbaSerialUnsupportedActivity;
