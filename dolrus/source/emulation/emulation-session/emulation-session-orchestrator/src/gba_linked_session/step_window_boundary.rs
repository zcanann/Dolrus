use common_errors::DolrusError;

use super::GbaLinkedSession;

impl GbaLinkedSession {
    /// Returns whether the next linked-session step must use the conservative
    /// cross-machine window.
    ///
    /// This is intentionally conservative for multi-machine sessions until the
    /// orchestrator can prove a serial transfer cannot start inside a wider
    /// window. A pre-step idle serial port is not enough: game code can start a
    /// transfer during the machine step, and linked secondaries must be
    /// activated at the correct emulated time.
    pub fn requires_conservative_step_window(&self) -> Result<bool, DolrusError> {
        if self.machines.len() <= 1 {
            return Ok(false);
        }

        let serial_port_states = self.collect_serial_port_states()?;
        if self
            .tracked_inflight_transfers
            .as_ref()
            .is_some_and(|tracked_inflight_transfers| !tracked_inflight_transfers.is_empty())
        {
            return Ok(true);
        }
        if !self
            .collect_pending_joybus_host_command_requests(&serial_port_states)
            .is_empty()
        {
            return Ok(true);
        }
        if serial_port_states
            .iter()
            .any(|serial_port_state| serial_port_state.active_transfer().is_some())
        {
            return Ok(true);
        }

        Ok(true)
    }
}
