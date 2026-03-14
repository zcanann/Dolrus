mod gba_linked_session;
mod gba_linked_session_step_outcome;
mod gba_multiplayer_link_step_outcome;
mod gba_normal_link_step_outcome;

#[cfg(test)]
mod gba_linked_session_tests;

pub use gba_linked_session::GbaLinkedSession;
pub use gba_linked_session_step_outcome::GbaLinkedSessionStepOutcome;
pub use gba_multiplayer_link_step_outcome::GbaMultiplayerLinkStepOutcome;
pub use gba_normal_link_step_outcome::GbaNormalLinkStepOutcome;
