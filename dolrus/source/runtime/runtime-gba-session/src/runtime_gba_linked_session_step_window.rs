//! Deterministic step-window policy for linked GBA runtime sessions.
//!
//! This module owns the runtime-layer decision for how much emulated time a
//! linked GBA session may advance before the coordinator reconciles machines
//! and host-facing outcomes. The policy must be derived from deterministic
//! emulated state, never from wall-clock jitter, worker duration, repaint
//! cadence, or audio queue pressure.
//!
//! Boundary sources that can force conservative windows are:
//!
//! - machine hardware boundaries surfaced by the GBA machine step model.
//! - cross-machine boundaries such as link cable and JoyBus rendezvous points.
//! - scheduled TAS or physical device events at exact emulated timestamps.
//! - deterministic observations such as tracing, breakpoints, or diagnostics.
//! - host-publication points only when deterministic publication is part of the contract.

const CONSERVATIVE_SESSION_STEP_WINDOW_CYCLE_COUNT: u32 = 4096;
const SINGLE_CONSOLE_QUIET_SESSION_STEP_WINDOW_CYCLE_COUNT: u32 = 32768;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RuntimeGbaLinkedSessionStepWindowPolicy {
    conservative_max_cycle_count: u32,
    quiet_max_cycle_count: u32,
}

impl RuntimeGbaLinkedSessionStepWindowPolicy {
    pub(crate) const fn live_desktop(console_count: usize) -> Self {
        let quiet_max_cycle_count = if console_count <= 1 {
            SINGLE_CONSOLE_QUIET_SESSION_STEP_WINDOW_CYCLE_COUNT
        } else {
            CONSERVATIVE_SESSION_STEP_WINDOW_CYCLE_COUNT
        };
        Self {
            conservative_max_cycle_count: CONSERVATIVE_SESSION_STEP_WINDOW_CYCLE_COUNT,
            quiet_max_cycle_count,
        }
    }

    #[cfg(test)]
    const fn with_cycle_counts(
        conservative_max_cycle_count: u32,
        quiet_max_cycle_count: u32,
    ) -> Self {
        Self {
            conservative_max_cycle_count,
            quiet_max_cycle_count,
        }
    }

    pub(crate) fn next_step_cycle_count(
        &self,
        remaining_elapsed_cycles: u32,
        boundary_state: RuntimeGbaLinkedSessionStepBoundaryState,
    ) -> u32 {
        if remaining_elapsed_cycles == 0 {
            return 0;
        }

        let max_cycle_count = if boundary_state.requires_conservative_window() {
            self.conservative_max_cycle_count
        } else {
            self.quiet_max_cycle_count
        };
        remaining_elapsed_cycles.min(max_cycle_count.max(1))
    }

    pub(crate) const fn requires_boundary_state(self) -> bool {
        self.conservative_max_cycle_count != self.quiet_max_cycle_count
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct RuntimeGbaLinkedSessionStepBoundaryState {
    cross_machine_boundary_sensitive: bool,
    deterministic_device_event_pending: bool,
    deterministic_observation_pending: bool,
    deterministic_host_publication_pending: bool,
}

impl RuntimeGbaLinkedSessionStepBoundaryState {
    pub(crate) const fn new() -> Self {
        Self {
            cross_machine_boundary_sensitive: false,
            deterministic_device_event_pending: false,
            deterministic_observation_pending: false,
            deterministic_host_publication_pending: false,
        }
    }

    pub(crate) const fn with_cross_machine_boundary_sensitivity(
        mut self,
        enabled: bool,
    ) -> Self {
        self.cross_machine_boundary_sensitive = enabled;
        self
    }

    pub(crate) const fn with_deterministic_observation_pending(
        mut self,
        pending: bool,
    ) -> Self {
        self.deterministic_observation_pending = pending;
        self
    }

    const fn requires_conservative_window(&self) -> bool {
        self.cross_machine_boundary_sensitive
            || self.deterministic_device_event_pending
            || self.deterministic_observation_pending
            || self.deterministic_host_publication_pending
    }
}

#[cfg(test)]
mod tests {
    use super::{RuntimeGbaLinkedSessionStepBoundaryState, RuntimeGbaLinkedSessionStepWindowPolicy, SINGLE_CONSOLE_QUIET_SESSION_STEP_WINDOW_CYCLE_COUNT};

    #[test]
    fn live_desktop_policy_widens_single_console_quiet_windows() {
        let policy = RuntimeGbaLinkedSessionStepWindowPolicy::live_desktop(1);
        let boundary_state = RuntimeGbaLinkedSessionStepBoundaryState::new();

        assert!(policy.requires_boundary_state());
        assert_eq!(
            policy.next_step_cycle_count(32769, boundary_state),
            SINGLE_CONSOLE_QUIET_SESSION_STEP_WINDOW_CYCLE_COUNT
        );
    }

    #[test]
    fn live_desktop_policy_keeps_single_console_diagnostics_conservative() {
        let policy = RuntimeGbaLinkedSessionStepWindowPolicy::live_desktop(1);
        let boundary_state = RuntimeGbaLinkedSessionStepBoundaryState::new().with_deterministic_observation_pending(true);

        assert_eq!(policy.next_step_cycle_count(32769, boundary_state), 4096);
    }

    #[test]
    fn live_desktop_policy_preserves_the_current_cap_for_multi_console_sessions() {
        let policy = RuntimeGbaLinkedSessionStepWindowPolicy::live_desktop(2);
        let boundary_state = RuntimeGbaLinkedSessionStepBoundaryState::new();

        assert!(!policy.requires_boundary_state());
        assert_eq!(policy.next_step_cycle_count(4097, boundary_state), 4096);
    }

    #[test]
    fn step_window_never_exceeds_remaining_elapsed_cycles() {
        let policy = RuntimeGbaLinkedSessionStepWindowPolicy::with_cycle_counts(4096, 32768);
        let boundary_state = RuntimeGbaLinkedSessionStepBoundaryState::new();

        assert_eq!(policy.next_step_cycle_count(1234, boundary_state), 1234);
    }

    #[test]
    fn quiet_windows_can_be_widened_by_policy() {
        let policy = RuntimeGbaLinkedSessionStepWindowPolicy::with_cycle_counts(4096, 32768);
        let boundary_state = RuntimeGbaLinkedSessionStepBoundaryState::new();

        assert_eq!(policy.next_step_cycle_count(65536, boundary_state), 32768);
    }

    #[test]
    fn boundary_state_is_not_needed_when_window_caps_match() {
        let policy = RuntimeGbaLinkedSessionStepWindowPolicy::with_cycle_counts(4096, 4096);

        assert!(!policy.requires_boundary_state());
    }

    #[test]
    fn boundary_state_is_needed_when_quiet_windows_can_widen() {
        let policy = RuntimeGbaLinkedSessionStepWindowPolicy::with_cycle_counts(4096, 32768);

        assert!(policy.requires_boundary_state());
    }

    #[test]
    fn deterministic_boundaries_contract_to_the_conservative_window() {
        let policy = RuntimeGbaLinkedSessionStepWindowPolicy::with_cycle_counts(4096, 32768);
        let boundary_state = RuntimeGbaLinkedSessionStepBoundaryState::new().with_cross_machine_boundary_sensitivity(true);

        assert_eq!(policy.next_step_cycle_count(65536, boundary_state), 4096);
    }

    #[test]
    fn deterministic_observation_boundaries_contract_to_the_conservative_window() {
        let policy = RuntimeGbaLinkedSessionStepWindowPolicy::with_cycle_counts(4096, 32768);
        let boundary_state = RuntimeGbaLinkedSessionStepBoundaryState::new().with_deterministic_observation_pending(true);

        assert_eq!(policy.next_step_cycle_count(65536, boundary_state), 4096);
    }
}
