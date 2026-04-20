mod gba_timer_control;
mod gba_timer_controller;
mod gba_timer_id;
mod gba_timer_step_outcome;

#[cfg(test)]
mod gba_timer_controller_tests;

pub use gba_timer_control::GbaTimerControl;
pub use gba_timer_controller::GbaTimerController;
pub use gba_timer_id::{GBA_TIMER_COUNT, GbaTimerId};
pub use gba_timer_step_outcome::{GbaTimerStepChunk, GbaTimerStepOutcome};
