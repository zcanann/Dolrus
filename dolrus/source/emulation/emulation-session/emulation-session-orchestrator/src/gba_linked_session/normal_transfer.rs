use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineStepOutcome;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferCompletion, GbaSerialTransferRequest};

use crate::GbaLinkedSessionMachineVec;

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub(super) fn normalize_prepared_normal_transfer_progress_after_machine_step(
        &mut self,
        prepared_serial_port_states: &[GbaSerialPortState],
        elapsed_cycles: u32,
    ) -> Result<(), DolrusError> {
        for (machine_index, prepared_serial_port_state) in prepared_serial_port_states.iter().enumerate() {
            let prepared_active_transfer = match prepared_serial_port_state.active_transfer() {
                Some(prepared_active_transfer) => prepared_active_transfer,
                None => continue,
            };
            let current_serial_port_state = self.machine(machine_index)?.serial_port_state()?;
            if current_serial_port_state.mode() != prepared_serial_port_state.mode()
                || current_serial_port_state.active_transfer_generation() == prepared_serial_port_state.active_transfer_generation()
            {
                continue;
            }

            let Some(current_active_transfer) = current_serial_port_state.active_transfer() else {
                continue;
            };
            if current_active_transfer.mode() != prepared_active_transfer.mode() {
                continue;
            }

            let expected_remaining_cycle_count = prepared_active_transfer
                .remaining_cycle_count()
                .saturating_sub(elapsed_cycles);
            let current_remaining_cycle_count = current_active_transfer.remaining_cycle_count();
            if current_remaining_cycle_count <= expected_remaining_cycle_count {
                continue;
            }

            self.machine_mut(machine_index)?
                .advance_serial_transfer_cycles(current_remaining_cycle_count - expected_remaining_cycle_count);
        }

        Ok(())
    }

    pub(super) fn activate_secondary_normal_transfers_with_elapsed(
        &mut self,
        transfer_cycle_count: u32,
        elapsed_transfer_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        self.activate_secondary_transfers_with_elapsed(elapsed_transfer_cycle_count, |secondary_machine| {
            secondary_machine.activate_secondary_normal_transfer(transfer_cycle_count)
        })
    }

    pub(super) fn complete_ready_normal_transfer(
        &mut self,
        transfer_mode: GbaSerialMode,
        machine_step_outcomes: &[GbaMachineStepOutcome],
    ) -> Result<Option<u32>, DolrusError> {
        let active_transfers = self.collect_active_normal_transfers(transfer_mode)?;
        if active_transfers
            .iter()
            .any(|(_, active_transfer)| !active_transfer.ready_to_finish())
        {
            return Ok(None);
        }
        let remaining_cycles_after_completion =
            self.collect_normal_completion_post_event_cycle_count(transfer_mode, machine_step_outcomes, &active_transfers)?;

        match transfer_mode {
            GbaSerialMode::Normal8 => self.finish_ready_normal_8_transfer(active_transfers, remaining_cycles_after_completion),
            GbaSerialMode::Normal32 => self.finish_ready_normal_32_transfer(active_transfers, remaining_cycles_after_completion),
            GbaSerialMode::Multiplayer | GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => Err(DolrusError::new(
                "gba linked session attempted to finish a non-normal transfer through the normal coordination seam",
            )),
        }
    }

    fn collect_active_normal_transfers(
        &self,
        transfer_mode: GbaSerialMode,
    ) -> Result<GbaLinkedSessionMachineVec<(usize, GbaSerialTransferRequest)>, DolrusError> {
        let mut active_transfers = GbaLinkedSessionMachineVec::new();
        for (machine_index, machine) in self.machines.iter().enumerate() {
            let Some(active_transfer) = machine.active_serial_transfer()? else {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to have an active {:?} transfer while coordinating a linked normal transfer",
                    transfer_mode
                )));
            };
            if active_transfer.mode() != transfer_mode {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to have an active {:?} transfer, but found {:?}",
                    transfer_mode,
                    active_transfer.mode()
                )));
            }
            active_transfers.push((machine_index, active_transfer));
        }

        Ok(active_transfers)
    }

    fn collect_normal_completion_post_event_cycle_count(
        &self,
        transfer_mode: GbaSerialMode,
        machine_step_outcomes: &[GbaMachineStepOutcome],
        active_transfers: &[(usize, GbaSerialTransferRequest)],
    ) -> Result<u32, DolrusError> {
        let mut expected_completion_post_event_cycle_count = None;

        for (machine_index, active_transfer) in active_transfers {
            let step_outcome = machine_step_outcomes.get(*machine_index).ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected a machine step outcome for machine {machine_index} while finishing a linked {:?} transfer",
                    transfer_mode
                ))
            })?;
            let completion_post_event_cycle_count = match step_outcome
                .serial_step_outcome()
                .transfer_ready_post_event_cycle_count()
            {
                Some(completion_post_event_cycle_count) => completion_post_event_cycle_count,
                None => {
                    if active_transfer.ready_to_finish() {
                        0
                    } else {
                        return Err(DolrusError::new(format!(
                            "gba linked session expected machine {machine_index} to expose {:?} completion timing before finishing a ready linked transfer",
                            transfer_mode
                        )));
                    }
                }
            };

            match expected_completion_post_event_cycle_count {
                Some(expected_completion_post_event_cycle_count) if completion_post_event_cycle_count != expected_completion_post_event_cycle_count => {
                    return Err(DolrusError::new(format!(
                        "gba linked session expected machine {machine_index} to expose {:?} completion timing {}, but found {}",
                        transfer_mode, expected_completion_post_event_cycle_count, completion_post_event_cycle_count
                    )));
                }
                Some(_) => {}
                None => expected_completion_post_event_cycle_count = Some(completion_post_event_cycle_count),
            }
        }

        expected_completion_post_event_cycle_count.ok_or_else(|| {
            DolrusError::new(format!(
                "gba linked session expected at least one active {:?} transfer while finishing a ready linked transfer",
                transfer_mode
            ))
        })
    }

    fn finish_ready_normal_8_transfer(
        &mut self,
        active_transfers: GbaLinkedSessionMachineVec<(usize, GbaSerialTransferRequest)>,
        remaining_cycles_after_completion: u32,
    ) -> Result<Option<u32>, DolrusError> {
        for (machine_index, _) in &active_transfers {
            let received_value = if *machine_index == 0 {
                0xFF
            } else {
                match active_transfers[*machine_index - 1].1 {
                    GbaSerialTransferRequest::Normal8 { send_data, .. } => send_data,
                    GbaSerialTransferRequest::Multiplayer { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
                        return Err(DolrusError::new(
                            "gba linked session encountered a non-normal-8 transfer while finishing a linked normal 8-bit transfer",
                        ));
                    }
                }
            };
            self.machine_mut(*machine_index)?
                .finish_serial_transfer(GbaSerialTransferCompletion::Normal8 { received_value }, Some(remaining_cycles_after_completion))?;
        }

        Ok(Some(remaining_cycles_after_completion))
    }

    fn finish_ready_normal_32_transfer(
        &mut self,
        active_transfers: GbaLinkedSessionMachineVec<(usize, GbaSerialTransferRequest)>,
        remaining_cycles_after_completion: u32,
    ) -> Result<Option<u32>, DolrusError> {
        for (machine_index, _) in &active_transfers {
            let received_value = if *machine_index == 0 {
                0xFFFF_FFFF
            } else {
                match active_transfers[*machine_index - 1].1 {
                    GbaSerialTransferRequest::Normal32 { send_data, .. } => send_data,
                    GbaSerialTransferRequest::Multiplayer { .. } | GbaSerialTransferRequest::Normal8 { .. } => {
                        return Err(DolrusError::new(
                            "gba linked session encountered a non-normal-32 transfer while finishing a linked normal 32-bit transfer",
                        ));
                    }
                }
            };
            self.machine_mut(*machine_index)?.finish_serial_transfer(
                GbaSerialTransferCompletion::Normal32 { received_value },
                Some(remaining_cycles_after_completion),
            )?;
        }

        Ok(Some(remaining_cycles_after_completion))
    }
}
