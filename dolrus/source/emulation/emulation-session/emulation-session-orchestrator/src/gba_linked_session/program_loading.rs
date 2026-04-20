use common_errors::DolrusError;
use emulation_gba_loader::{GbaProgramLoadReport, GbaProgramLoadRequest, GbaProgramLoader};
use emulation_gba_machine::GbaMachine;

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub fn current_machine_load_report(
        &self,
        console_index: usize,
    ) -> Result<Option<GbaProgramLoadReport>, DolrusError> {
        Self::build_machine_load_report_for_current_media_state(self.machine(console_index)?)
    }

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

    pub fn update_machine_cartridge_state(
        &mut self,
        console_index: usize,
        cartridge_save_bytes: Option<&[u8]>,
        queued_e_reader_scan_card_bytes: &[&[u8]],
    ) -> Result<GbaProgramLoadReport, DolrusError> {
        self.ensure_machine_program_replacement_is_idle(console_index)?;

        {
            let existing_load_report = self
                .machine_load_report(console_index)?
                .cloned()
                .ok_or_else(|| {
                    DolrusError::new(format!(
                        "gba linked session expected machine {console_index} to have a loaded program before updating cartridge state"
                    ))
                })?;
            if existing_load_report.cartridge_metadata().is_none() {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {console_index} to have a loaded cartridge before updating cartridge state"
                )));
            }

            let machine = self.machine_mut(console_index)?;
            if let Some(cartridge_save_bytes) = cartridge_save_bytes {
                machine.load_cartridge_save_bytes(cartridge_save_bytes)?;
            }
            for queued_scan_card_bytes in queued_e_reader_scan_card_bytes {
                machine.queue_cartridge_e_reader_scan_card_bytes(queued_scan_card_bytes)?;
            }
        }

        self.refresh_machine_load_report_for_current_media_state(console_index)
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

    pub(super) fn refresh_machine_load_report_for_current_media_state(
        &mut self,
        console_index: usize,
    ) -> Result<GbaProgramLoadReport, DolrusError> {
        let refreshed_load_report = self
            .current_machine_load_report(console_index)?
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected machine {console_index} to have a loaded program before refreshing cartridge metadata"
                ))
            })?;
        self.machine_load_reports[console_index] = Some(refreshed_load_report.clone());
        Ok(refreshed_load_report)
    }

    pub(super) fn refresh_machine_load_reports_for_changed_media_state(&mut self) -> Result<(), DolrusError> {
        let refreshed_machine_load_reports = self
            .machines
            .iter()
            .map(Self::build_machine_load_report_for_current_media_state)
            .collect::<Result<crate::GbaLinkedSessionMachineVec<_>, _>>()?;

        if *self.machine_load_reports != refreshed_machine_load_reports {
            *self.machine_load_reports = refreshed_machine_load_reports;
        }

        Ok(())
    }

    fn build_machine_load_report_for_current_media_state(machine: &GbaMachine) -> Result<Option<GbaProgramLoadReport>, DolrusError> {
        let Some(boot_path) = machine.loaded_program_boot_path()? else {
            return Ok(None);
        };

        Ok(Some(GbaProgramLoader::build_machine_load_report(machine, boot_path)?))
    }
}
