use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState};

use super::GbaLinkedSession;

impl GbaLinkedSession {
    /// Returns the largest currently proven quiet step-window limit for this
    /// linked session.
    ///
    /// `None` means the session must stay on its conservative cross-machine
    /// step window. Multi-machine idle serial ports can only widen when their
    /// configured transfer timing proves that a guest-started transfer cannot
    /// reach its completion deadline before the coordinator gets control again.
    pub fn quiet_step_window_cycle_limit(&self) -> Result<Option<u32>, DolrusError> {
        if self.machines.len() <= 1 {
            return Ok(Some(u32::MAX));
        }

        let serial_port_states = self.collect_serial_port_states()?;
        if self
            .tracked_inflight_transfers
            .as_ref()
            .is_some_and(|tracked_inflight_transfers| !tracked_inflight_transfers.is_empty())
        {
            return Ok(None);
        }
        if !self
            .collect_pending_joybus_host_command_requests(&serial_port_states)
            .is_empty()
        {
            return Ok(None);
        }
        if serial_port_states
            .iter()
            .any(|serial_port_state| serial_port_state.active_transfer().is_some())
        {
            return Ok(None);
        }

        Ok(serial_start_deadline_cycle_limit(&serial_port_states))
    }

    /// Returns whether the next linked-session step must use the conservative
    /// cross-machine window.
    ///
    /// Prefer `quiet_step_window_cycle_limit()` when the caller can consume a
    /// bounded quiet limit rather than a boolean fallback.
    pub fn requires_conservative_step_window(&self) -> Result<bool, DolrusError> {
        Ok(self.quiet_step_window_cycle_limit()?.is_none())
    }
}

fn serial_start_deadline_cycle_limit(serial_port_states: &[GbaSerialPortState]) -> Option<u32> {
    serial_port_states
        .iter()
        .map(serial_port_start_deadline_cycle_limit)
        .try_fold(u32::MAX, |current_limit, port_limit| port_limit.map(|port_limit| current_limit.min(port_limit)))
}

fn serial_port_start_deadline_cycle_limit(serial_port_state: &GbaSerialPortState) -> Option<u32> {
    match serial_port_state.mode() {
        GbaSerialMode::Multiplayer | GbaSerialMode::Normal8 | GbaSerialMode::Normal32 => serial_port_state
            .configured_transfer_cycle_count()
            .map(|cycle_count| cycle_count.saturating_sub(1).max(1)),
        GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => None,
    }
}
