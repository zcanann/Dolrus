use common_errors::DolrusError;
use emulation_gba_loader::{GbaProgramLoadReport, GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::GbaMachine;

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub fn load_machine_program(
        &mut self,
        console_index: usize,
        load_request: GbaProgramLoadRequest<'_>,
    ) -> Result<GbaProgramLoadReport, DolrusError> {
        self.ensure_machine_program_replacement_is_idle(console_index)?;

        let (machine, load_report) = GbaProgramLoader::load_machine(load_request)?;
        self.replace_machine_program(console_index, machine, Some(load_report.clone()))?;

        Ok(load_report)
    }

    pub fn clear_machine_program(
        &mut self,
        console_index: usize,
    ) -> Result<(), DolrusError> {
        self.ensure_machine_program_replacement_is_idle(console_index)?;
        self.replace_machine_program(console_index, GbaMachine::new()?, None)
    }

    pub fn queue_machine_e_reader_scan_card_bytes(
        &mut self,
        console_index: usize,
        scan_card_bytes: &[u8],
    ) -> Result<GbaProgramLoadReport, DolrusError> {
        let refreshed_load_report = {
            let existing_load_report = self
                .machine_load_report(console_index)?
                .cloned()
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba linked session expected machine {console_index} to have a loaded program before queueing e-reader scan cards"
                    ))
                })?;
            let machine = self.machine_mut(console_index)?;
            machine.queue_cartridge_e_reader_scan_card_bytes(scan_card_bytes)?;
            GbaProgramLoader::build_machine_load_report(machine, existing_load_report.boot_path())?
        };

        self.machine_load_reports[console_index] = Some(refreshed_load_report.clone());
        Ok(refreshed_load_report)
    }

    fn ensure_machine_program_replacement_is_idle(
        &self,
        console_index: usize,
    ) -> Result<(), DolrusError> {
        self.machine(console_index)?;
        let serial_port_states = self.collect_serial_port_states()?;

        let active_transfer_count = serial_port_states
            .iter()
            .filter(|serial_port_state| serial_port_state.active_transfer().is_some())
            .count();
        if active_transfer_count != 0 {
            let active_console_label = if active_transfer_count == 1 { "console" } else { "consoles" };
            return Err(DolrusError::new(format!(
                "gba linked session cannot replace machine {console_index} while {active_transfer_count} attached {active_console_label} remain in an active linked serial transfer"
            )));
        }

        let pending_joybus_host_command_count = self
            .collect_pending_joybus_host_command_requests(&serial_port_states)
            .len();
        if pending_joybus_host_command_count != 0 {
            let blocked_console_label = if pending_joybus_host_command_count == 1 { "console" } else { "consoles" };
            return Err(DolrusError::new(format!(
                "gba linked session cannot replace machine {console_index} while {pending_joybus_host_command_count} attached {blocked_console_label} remain blocked on pending JoyBus host work"
            )));
        }

        Ok(())
    }

    fn replace_machine_program(
        &mut self,
        console_index: usize,
        replacement_machine: GbaMachine,
        replacement_load_report: Option<GbaProgramLoadReport>,
    ) -> Result<(), DolrusError> {
        self.machine(console_index)?;
        self.machines[console_index] = replacement_machine;
        self.machine_load_reports[console_index] = replacement_load_report;
        self.tracked_inflight_transfers = None;
        self.synchronize_topology()
    }
}
