use std::mem;

use common_errors::DolrusError;
use emulation_gba_loader::{GbaProgramLoadReport, GbaProgramLoadRequest};
use emulation_session_orchestrator::{
    GbaLinkedSession, GbaLinkedSessionBlockedJoybusHostWorkBatch, GbaLinkedSessionCompletedFramePublication, GbaLinkedSessionStepOutcome,
};
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_driver_reporting::HeadlessGbaLinkedSessionStepReport;
#[cfg(test)]
use crate::headless_gba_linked_session_driver_reporting::{HeadlessGbaLinkedSessionJoybusHostCommandWaitReport, HeadlessGbaLinkedSessionServicedJoybusCommand};
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

#[derive(Debug)]
pub(crate) struct HeadlessGbaLinkedSessionDriver {
    linked_session: Box<GbaLinkedSession>,
    execution_diagnostics_enabled: bool,
    machine_media_provenances: Vec<Option<HeadlessGbaLinkedSessionProgramMediaProvenance>>,
    machine_cartridge_rom_source_paths: Vec<Option<String>>,
    queued_completed_frame_publications: Vec<GbaLinkedSessionCompletedFramePublication>,
}

impl HeadlessGbaLinkedSessionDriver {
    pub(crate) fn new(
        session_id: SessionId,
        machine_count: usize,
    ) -> Result<Self, DolrusError> {
        Ok(Self::from_linked_session(GbaLinkedSession::new(session_id, machine_count)?))
    }

    pub(crate) fn from_linked_session(linked_session: GbaLinkedSession) -> Self {
        let machine_count = linked_session.topology_summary().console_handles().len();
        Self {
            linked_session: Box::new(linked_session),
            execution_diagnostics_enabled: true,
            machine_media_provenances: vec![None; machine_count],
            machine_cartridge_rom_source_paths: vec![None; machine_count],
            queued_completed_frame_publications: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn from_program_load_requests(
        session_id: SessionId,
        machine_load_requests: &[GbaProgramLoadRequest<'_>],
    ) -> Result<Self, DolrusError> {
        let optional_machine_load_requests = machine_load_requests
            .iter()
            .cloned()
            .map(Some)
            .collect::<Vec<_>>();

        Self::from_optional_program_load_requests(session_id, &optional_machine_load_requests)
    }

    #[cfg(test)]
    pub(crate) fn from_optional_program_load_requests(
        session_id: SessionId,
        machine_load_requests: &[Option<GbaProgramLoadRequest<'_>>],
    ) -> Result<Self, DolrusError> {
        let mut driver = Self::new(session_id, machine_load_requests.len())?;
        driver.load_optional_program_requests(machine_load_requests)?;
        Ok(driver)
    }

    #[cfg(test)]
    pub(crate) fn from_machine_count_and_optional_program_load_requests(
        session_id: SessionId,
        machine_count: usize,
        machine_load_requests: &[Option<GbaProgramLoadRequest<'_>>],
    ) -> Result<Self, DolrusError> {
        if machine_load_requests.len() > machine_count {
            return Err(DolrusError::new(format!(
                "gba linked session expected at most {machine_count} optional program load request slots, but received {}",
                machine_load_requests.len()
            )));
        }

        let mut driver = Self::new(session_id, machine_count)?;
        driver.load_optional_program_requests(machine_load_requests)?;
        Ok(driver)
    }

    pub(crate) fn from_machine_count_and_owned_program_load_requests(
        session_id: SessionId,
        machine_count: usize,
        owned_machine_load_requests: &[Option<HeadlessOwnedGbaProgramLoadRequest>],
    ) -> Result<Self, DolrusError> {
        if owned_machine_load_requests.len() > machine_count {
            return Err(DolrusError::new(format!(
                "gba linked session expected at most {machine_count} optional program load request slots, but received {}",
                owned_machine_load_requests.len()
            )));
        }

        let mut driver = Self::new(session_id, machine_count)?;
        for (console_index, owned_machine_load_request) in owned_machine_load_requests.iter().enumerate() {
            if let Some(owned_machine_load_request) = owned_machine_load_request {
                driver.load_machine_program_with_provenance(
                    console_index,
                    owned_machine_load_request.as_program_load_request(),
                    owned_machine_load_request.provenance(),
                    owned_machine_load_request.cartridge_rom_source_path(),
                )?;
            }
        }

        Ok(driver)
    }

    pub(crate) fn linked_session(&self) -> &GbaLinkedSession {
        &self.linked_session
    }

    pub(crate) fn set_execution_diagnostics_enabled(
        &mut self,
        enabled: bool,
    ) -> Result<(), DolrusError> {
        self.execution_diagnostics_enabled = enabled;
        self.linked_session
            .set_execution_diagnostics_enabled_for_all_machines(enabled)
    }

    pub(crate) fn current_machine_load_report(
        &self,
        console_index: usize,
    ) -> Result<Option<GbaProgramLoadReport>, DolrusError> {
        self.linked_session.current_machine_load_report(console_index)
    }

    pub(crate) fn cartridge_save_bytes(
        &self,
        console_index: usize,
    ) -> Result<Option<Vec<u8>>, DolrusError> {
        self.linked_session
            .machine(console_index)?
            .cartridge_save_bytes()
    }

    pub(crate) fn machine_media_provenance(
        &self,
        console_index: usize,
    ) -> Result<Option<HeadlessGbaLinkedSessionProgramMediaProvenance>, DolrusError> {
        self.linked_session.machine(console_index)?;
        Ok(self
            .machine_media_provenances
            .get(console_index)
            .copied()
            .flatten())
    }

    pub(crate) fn machine_cartridge_rom_source_path(
        &self,
        console_index: usize,
    ) -> Result<Option<&str>, DolrusError> {
        self.linked_session.machine(console_index)?;
        Ok(self
            .machine_cartridge_rom_source_paths
            .get(console_index)
            .and_then(Option::as_deref))
    }

    #[cfg(test)]
    pub(crate) fn load_machine_program(
        &mut self,
        console_index: usize,
        load_request: GbaProgramLoadRequest<'_>,
    ) -> Result<GbaProgramLoadReport, DolrusError> {
        self.load_machine_program_with_provenance(
            console_index,
            load_request,
            HeadlessGbaLinkedSessionProgramMediaProvenance::DriverProvided,
            None,
        )
    }

    pub(crate) fn load_machine_program_with_provenance(
        &mut self,
        console_index: usize,
        load_request: GbaProgramLoadRequest<'_>,
        provenance: HeadlessGbaLinkedSessionProgramMediaProvenance,
        cartridge_rom_source_path: Option<&str>,
    ) -> Result<GbaProgramLoadReport, DolrusError> {
        let load_report = self
            .linked_session
            .load_machine_program(console_index, load_request)?;
        self.linked_session
            .set_execution_diagnostics_enabled_for_all_machines(self.execution_diagnostics_enabled)?;
        let machine_media_provenance_slot = self
            .machine_media_provenances
            .get_mut(console_index)
            .ok_or_else(|| DolrusError::new(format!("gba linked session expected GBA console {console_index} to exist")))?;
        *machine_media_provenance_slot = Some(provenance);
        let machine_cartridge_rom_source_path_slot = self
            .machine_cartridge_rom_source_paths
            .get_mut(console_index)
            .ok_or_else(|| DolrusError::new(format!("gba linked session expected GBA console {console_index} to exist")))?;
        *machine_cartridge_rom_source_path_slot = cartridge_rom_source_path.map(ToOwned::to_owned);
        self.queued_completed_frame_publications.clear();
        Ok(load_report)
    }

    pub(crate) fn clear_machine_program(
        &mut self,
        console_index: usize,
    ) -> Result<(), DolrusError> {
        self.linked_session.clear_machine_program(console_index)?;
        self.linked_session
            .set_execution_diagnostics_enabled_for_all_machines(self.execution_diagnostics_enabled)?;
        let machine_media_provenance_slot = self
            .machine_media_provenances
            .get_mut(console_index)
            .ok_or_else(|| DolrusError::new(format!("gba linked session expected GBA console {console_index} to exist")))?;
        *machine_media_provenance_slot = None;
        let machine_cartridge_rom_source_path_slot = self
            .machine_cartridge_rom_source_paths
            .get_mut(console_index)
            .ok_or_else(|| DolrusError::new(format!("gba linked session expected GBA console {console_index} to exist")))?;
        *machine_cartridge_rom_source_path_slot = None;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(())
    }

    pub(crate) fn update_machine_cartridge_state(
        &mut self,
        console_index: usize,
        cartridge_save_bytes: Option<&[u8]>,
        queued_e_reader_scan_card_bytes: &[&[u8]],
    ) -> Result<GbaProgramLoadReport, DolrusError> {
        let refreshed_load_report = self
            .linked_session
            .update_machine_cartridge_state(console_index, cartridge_save_bytes, queued_e_reader_scan_card_bytes)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(refreshed_load_report)
    }

    pub(crate) fn set_machine_cartridge_light_sensor_luminance_level(
        &mut self,
        console_index: usize,
        luminance_level: u8,
    ) -> Result<(), DolrusError> {
        self.linked_session
            .set_machine_cartridge_light_sensor_luminance_level(console_index, luminance_level)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(())
    }

    pub(crate) fn set_machine_cartridge_gyro_sensor_sample(
        &mut self,
        console_index: usize,
        sample: u16,
    ) -> Result<(), DolrusError> {
        self.linked_session
            .set_machine_cartridge_gyro_sensor_sample(console_index, sample)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(())
    }

    pub(crate) fn set_machine_cartridge_tilt_sensor_sample_levels(
        &mut self,
        console_index: usize,
        x_sample: u16,
        y_sample: u16,
    ) -> Result<(), DolrusError> {
        self.linked_session
            .set_machine_cartridge_tilt_sensor_sample_levels(console_index, x_sample, y_sample)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(())
    }

    pub(crate) fn set_machine_cartridge_e_reader_scan_enabled(
        &mut self,
        console_index: usize,
        scan_enabled: bool,
    ) -> Result<(), DolrusError> {
        self.linked_session
            .set_machine_cartridge_e_reader_scan_enabled(console_index, scan_enabled)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(())
    }

    pub(crate) fn set_machine_cartridge_e_reader_scan_height(
        &mut self,
        console_index: usize,
        configured_scan_height: u16,
    ) -> Result<(), DolrusError> {
        self.linked_session
            .set_machine_cartridge_e_reader_scan_height(console_index, configured_scan_height)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(())
    }

    pub(crate) fn advance_machine_cartridge_e_reader_scanline(
        &mut self,
        console_index: usize,
    ) -> Result<(), DolrusError> {
        self.linked_session
            .advance_machine_cartridge_e_reader_scanline(console_index)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(())
    }

    pub(crate) fn reset_machine_cartridge_e_reader(
        &mut self,
        console_index: usize,
    ) -> Result<(), DolrusError> {
        self.linked_session
            .reset_machine_cartridge_e_reader(console_index)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(())
    }

    pub(crate) fn set_pressed_keys(
        &mut self,
        console_index: usize,
        pressed_keys_mask: u16,
    ) -> Result<bool, DolrusError> {
        let keypad_irq_requested = self
            .linked_session
            .set_pressed_keys(console_index, pressed_keys_mask)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(keypad_irq_requested)
    }

    pub(crate) fn step_machine_until_executed_arm7tdmi_instruction_count(
        &mut self,
        console_index: usize,
        target_instruction_count: u32,
    ) -> Result<(), DolrusError> {
        let bootstrap_outcome = self
            .linked_session
            .step_console_until_executed_arm7tdmi_instruction_count_with_outcome(console_index, target_instruction_count)?;
        self.queued_completed_frame_publications
            .extend(bootstrap_outcome.completed_frame_publications().iter().cloned());
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn wait_until_pending_joybus_host_command_requests(&mut self) -> Result<HeadlessGbaLinkedSessionJoybusHostCommandWaitReport, DolrusError> {
        let wait_outcome = self
            .linked_session
            .wait_until_pending_joybus_host_command_requests()?;
        self.queued_completed_frame_publications
            .extend(wait_outcome.completed_frame_publications().iter().cloned());

        Ok(HeadlessGbaLinkedSessionJoybusHostCommandWaitReport::new(wait_outcome))
    }

    pub(crate) fn execute_joybus_command_packet(
        &mut self,
        console_index: usize,
        command_packet: &[u8],
    ) -> Result<([u8; 5], usize), DolrusError> {
        let joybus_response = self
            .linked_session
            .execute_joybus_command_packet(console_index, command_packet)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(joybus_response)
    }

    pub(crate) fn prime_game_boy_player_joybus_mode(
        &mut self,
        console_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> Result<(), DolrusError> {
        self.linked_session
            .set_game_boy_player_joybus_mode(console_index, joybus_control, joybus_status)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(())
    }

    pub(crate) fn prime_game_boy_player_joybus_host_transfer_request(
        &mut self,
        console_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Result<(), DolrusError> {
        self.linked_session
            .set_game_boy_player_joybus_host_transfer_request(console_index, joybus_control, joybus_status, joybus_transmit_data)?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn write_key_control_for_test(
        &mut self,
        console_index: usize,
        key_control: u16,
    ) -> Result<(), DolrusError> {
        self.linked_session
            .write_key_control(console_index, key_control)?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn write_game_boy_player_joybus_status_for_test(
        &mut self,
        console_index: usize,
        joybus_status: u16,
    ) -> Result<(), DolrusError> {
        self.linked_session
            .write_game_boy_player_joybus_status(console_index, joybus_status)?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<HeadlessGbaLinkedSessionStepReport, DolrusError> {
        let step_outcome = self.linked_session.step(elapsed_cycles)?;
        self.queued_completed_frame_publications
            .extend(step_outcome.completed_frame_publications().iter().cloned());

        Ok(Self::build_step_report(step_outcome))
    }

    pub(crate) fn step_and_service_blocked_joybus_host_work(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<(HeadlessGbaLinkedSessionStepReport, Option<GbaLinkedSessionBlockedJoybusHostWorkBatch>), DolrusError> {
        let stepped_outcome = self
            .linked_session
            .step_and_service_blocked_joybus_host_command_batch(elapsed_cycles)?;
        let (step_outcome, blocked_joybus_host_work_batch) = stepped_outcome.into_parts();

        if blocked_joybus_host_work_batch.is_some() {
            self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        }

        self.queued_completed_frame_publications
            .extend(step_outcome.completed_frame_publications().iter().cloned());

        Ok((Self::build_step_report(step_outcome), blocked_joybus_host_work_batch))
    }

    fn build_step_report(step_outcome: GbaLinkedSessionStepOutcome) -> HeadlessGbaLinkedSessionStepReport {
        HeadlessGbaLinkedSessionStepReport::new(step_outcome)
    }

    pub(crate) fn drain_completed_frame_publications(&mut self) -> Vec<GbaLinkedSessionCompletedFramePublication> {
        mem::take(&mut self.queued_completed_frame_publications)
    }

    #[cfg(test)]
    fn service_next_pending_joybus_host_command(&mut self) -> Result<Option<HeadlessGbaLinkedSessionServicedJoybusCommand>, DolrusError> {
        let Some(serviced_command) = self
            .service_pending_joybus_host_command_batch(1)?
            .into_iter()
            .next()
        else {
            return Ok(None);
        };

        Ok(Some(serviced_command))
    }

    #[cfg(test)]
    pub(crate) fn service_pending_joybus_host_command_batch(
        &mut self,
        target_request_count: usize,
    ) -> Result<Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>, DolrusError> {
        let serviced_commands = self
            .linked_session
            .service_pending_joybus_host_command_batch(target_request_count)?
            .into_iter()
            .collect();
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(serviced_commands)
    }

    #[cfg(test)]
    pub(crate) fn service_blocked_joybus_host_work(
        &mut self,
        step_report: &HeadlessGbaLinkedSessionStepReport,
    ) -> Result<GbaLinkedSessionBlockedJoybusHostWorkBatch, DolrusError> {
        let blocked_joybus_host_work_batch = self
            .linked_session
            .service_blocked_joybus_host_command_batch(step_report.pending_joybus_host_command_requests())?;
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        Ok(blocked_joybus_host_work_batch)
    }

    pub(crate) fn wait_for_and_service_pending_joybus_host_command_batch(&mut self) -> Result<GbaLinkedSessionBlockedJoybusHostWorkBatch, DolrusError> {
        let waited_batch = self
            .linked_session
            .wait_for_and_service_pending_joybus_host_command_batch()?;
        let (completed_frame_publications, blocked_joybus_host_work_batch) = waited_batch.into_parts();
        self.discard_queued_completed_frame_publications_after_out_of_band_state_update();
        self.queued_completed_frame_publications
            .extend(completed_frame_publications);

        Ok(blocked_joybus_host_work_batch)
    }

    #[cfg(test)]
    pub(crate) fn queued_completed_frame_publication_count(&self) -> usize {
        self.queued_completed_frame_publications.len()
    }

    fn discard_queued_completed_frame_publications_after_out_of_band_state_update(&mut self) {
        self.queued_completed_frame_publications.clear();
    }

    #[cfg(test)]
    fn load_optional_program_requests(
        &mut self,
        machine_load_requests: &[Option<GbaProgramLoadRequest<'_>>],
    ) -> Result<(), DolrusError> {
        for (console_index, machine_load_request) in machine_load_requests.iter().enumerate() {
            if let Some(machine_load_request) = machine_load_request {
                self.load_machine_program(console_index, machine_load_request.clone())?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
#[path = "headless_gba_linked_session_driver_tests.rs"]
mod tests;
