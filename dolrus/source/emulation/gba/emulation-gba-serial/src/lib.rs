mod gba_serial_control;
mod gba_serial_controller;
mod gba_serial_mode;
mod gba_serial_multiplayer_baud_rate;

#[cfg(test)]
mod gba_serial_controller_tests;

pub use gba_serial_control::GbaSerialControl;
pub use gba_serial_controller::GbaSerialController;
pub use gba_serial_mode::GbaSerialMode;
pub use gba_serial_multiplayer_baud_rate::GbaSerialMultiplayerBaudRate;
