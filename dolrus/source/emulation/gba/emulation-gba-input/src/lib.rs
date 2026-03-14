mod gba_input_controller;
mod gba_key;
mod gba_key_control;
mod gba_key_interrupt_condition;

#[cfg(test)]
mod gba_input_controller_tests;

pub use gba_input_controller::GbaInputController;
pub use gba_key::{GBA_KEY_COUNT, GBA_KEY_MASK, GbaKey};
pub use gba_key_control::GbaKeyControl;
pub use gba_key_interrupt_condition::GbaKeyInterruptCondition;
