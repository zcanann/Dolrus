use std::mem;

use common_errors::DolrusError;
use emulation_gba_loader::{GbaProgramLoadReport, GbaProgramLoadRequest};
use emulation_session_orchestrator::{GbaLinkedSession, GbaLinkedSessionCompletedFramePublication};
use emulation_session_types::SessionId;

use crate::headless_gba_linked_session_driver_reporting::{
    HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest, HeadlessGbaLinkedSessionServicedJoybusCommand, HeadlessGbaLinkedSessionStepReport,
};
use crate::headless_gba_linked_session_program_load_files::HeadlessOwnedGbaProgramLoadRequest;
use crate::headless_gba_linked_session_program_media_provenance::HeadlessGbaLinkedSessionProgramMediaProvenance;

const GBA_ARM7TDMI_BOOTSTRAP_ZERO_PROGRESS_STEP_LIMIT: u32 = 1_000_000;

#[derive(Debug)]
pub(crate) struct HeadlessGbaLinkedSessionDriver {
    linked_session: Box<GbaLinkedSession>,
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
            machine_media_provenances: vec![None; machine_count],
            machine_cartridge_rom_source_paths: vec![None; machine_count],
            queued_completed_frame_publications: Vec::new(),
        }
    }

    pub(crate) fn from_program_load_requests(
        session_id: SessionId,
        machine_load_requests: &[GbaProgramLoadRequest<'_>],
    ) -> Result<Self, DolrusError> {
        let optional_machine_load_requests = machine_load_requests
            .iter()
            .copied()
            .map(Some)
            .collect::<Vec<_>>();

        Self::from_optional_program_load_requests(session_id, &optional_machine_load_requests)
    }

    pub(crate) fn from_optional_program_load_requests(
        session_id: SessionId,
        machine_load_requests: &[Option<GbaProgramLoadRequest<'_>>],
    ) -> Result<Self, DolrusError> {
        let mut driver = Self::new(session_id, machine_load_requests.len())?;
        driver.load_optional_program_requests(machine_load_requests)?;
        Ok(driver)
    }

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

    pub(crate) fn machine_load_report(
        &self,
        console_index: usize,
    ) -> Result<Option<&GbaProgramLoadReport>, DolrusError> {
        self.linked_session.machine_load_report(console_index)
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
        self.queued_completed_frame_publications.clear();
        Ok(())
    }

    pub(crate) fn set_pressed_keys(
        &mut self,
        console_index: usize,
        pressed_keys_mask: u16,
    ) -> Result<bool, DolrusError> {
        self.linked_session
            .set_pressed_keys(console_index, pressed_keys_mask)
    }

    pub(crate) fn step_machine_until_executed_arm7tdmi_instruction_count(
        &mut self,
        console_index: usize,
        target_instruction_count: u32,
    ) -> Result<(), DolrusError> {
        let machine = self.linked_session.machine_mut(console_index)?;
        let mut executed_instruction_count = 0u32;
        let mut consecutive_zero_progress_step_count = 0u32;

        while executed_instruction_count < target_instruction_count {
            let step_outcome = machine.step(1)?;
            let executed_instruction_count_this_step = step_outcome.executed_arm7tdmi_instruction_count();
            if executed_instruction_count_this_step == 0 {
                consecutive_zero_progress_step_count = consecutive_zero_progress_step_count
                    .checked_add(1)
                    .ok_or_else(|| DolrusError::new("app-headless ARM7TDMI bootstrap zero-progress step count overflowed"))?;
                if consecutive_zero_progress_step_count > GBA_ARM7TDMI_BOOTSTRAP_ZERO_PROGRESS_STEP_LIMIT {
                    return Err(DolrusError::new(format!(
                        "app-headless could not bootstrap GBA console {console_index} because machine stepping made no ARM7TDMI progress for {} one-cycle steps",
                        GBA_ARM7TDMI_BOOTSTRAP_ZERO_PROGRESS_STEP_LIMIT
                    )));
                }
                continue;
            }
            consecutive_zero_progress_step_count = 0;
            executed_instruction_count = executed_instruction_count
                .checked_add(executed_instruction_count_this_step)
                .ok_or_else(|| DolrusError::new("app-headless ARM7TDMI bootstrap instruction count overflowed"))?;
            if executed_instruction_count > target_instruction_count {
                return Err(DolrusError::new(format!(
                    "app-headless expected exactly {target_instruction_count} ARM7TDMI bootstrap instructions for GBA console {console_index}, but machine stepping executed {executed_instruction_count}"
                )));
            }
        }

        Ok(())
    }

    pub(crate) fn execute_joybus_command_packet(
        &mut self,
        console_index: usize,
        command_packet: &[u8],
    ) -> Result<([u8; 5], usize), DolrusError> {
        self.linked_session
            .execute_joybus_command_packet(console_index, command_packet)
    }

    pub(crate) fn prime_game_boy_player_joybus_mode(
        &mut self,
        console_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> Result<(), DolrusError> {
        let machine = self.linked_session.machine_mut(console_index)?;
        machine.write_serial_mode_control(0xC000)?;
        machine.write_serial_joybus_control(joybus_control)?;
        machine.write_serial_joybus_status(joybus_status)?;
        Ok(())
    }

    pub(crate) fn prime_game_boy_player_joybus_host_transfer_request(
        &mut self,
        console_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Result<(), DolrusError> {
        self.prime_game_boy_player_joybus_mode(console_index, joybus_control, joybus_status)?;
        let machine = self.linked_session.machine_mut(console_index)?;
        machine.write_serial_joybus_transmit_data(joybus_transmit_data)?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn linked_session_mut(&mut self) -> &mut GbaLinkedSession {
        &mut self.linked_session
    }

    pub(crate) fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<HeadlessGbaLinkedSessionStepReport, DolrusError> {
        let step_outcome = self.linked_session.step(elapsed_cycles)?;
        let completed_frame_publication_count = step_outcome.completed_frame_publications().len();
        let pending_joybus_host_command_requests = step_outcome
            .pending_joybus_host_command_requests()
            .iter()
            .copied()
            .map(HeadlessGbaLinkedSessionBlockedJoybusHostCommandRequest::from)
            .collect();

        self.queued_completed_frame_publications
            .extend(step_outcome.completed_frame_publications().iter().cloned());

        Ok(HeadlessGbaLinkedSessionStepReport::new(
            completed_frame_publication_count,
            step_outcome.machine_step_outcomes().len(),
            pending_joybus_host_command_requests,
        ))
    }

    pub(crate) fn drain_completed_frame_publications(&mut self) -> Vec<GbaLinkedSessionCompletedFramePublication> {
        mem::take(&mut self.queued_completed_frame_publications)
    }

    fn service_next_pending_joybus_host_command(&mut self) -> Result<Option<HeadlessGbaLinkedSessionServicedJoybusCommand>, DolrusError> {
        let Some(request) = self
            .linked_session
            .pending_joybus_host_command_requests()?
            .into_iter()
            .next()
        else {
            return Ok(None);
        };

        Ok(Some(HeadlessGbaLinkedSessionServicedJoybusCommand::from(
            self.linked_session
                .execute_pending_joybus_host_command(request)?,
        )))
    }

    pub(crate) fn service_pending_joybus_host_command_batch(
        &mut self,
        target_request_count: usize,
    ) -> Result<Vec<HeadlessGbaLinkedSessionServicedJoybusCommand>, DolrusError> {
        let mut serviced_commands = Vec::new();

        while serviced_commands.len() < target_request_count {
            let Some(serviced_command) = self.service_next_pending_joybus_host_command()? else {
                break;
            };
            serviced_commands.push(serviced_command);
        }

        Ok(serviced_commands)
    }

    #[cfg(test)]
    pub(crate) fn queued_completed_frame_publication_count(&self) -> usize {
        self.queued_completed_frame_publications.len()
    }

    fn load_optional_program_requests(
        &mut self,
        machine_load_requests: &[Option<GbaProgramLoadRequest<'_>>],
    ) -> Result<(), DolrusError> {
        for (console_index, machine_load_request) in machine_load_requests.iter().enumerate() {
            if let Some(machine_load_request) = machine_load_request {
                self.load_machine_program(console_index, *machine_load_request)?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
#[path = "headless_gba_linked_session_driver_tests.rs"]
mod tests;
