use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineStepOutcome;
use emulation_gba_serial::{GbaSerialMode, GbaSerialTransferCompletion, GbaSerialTransferRequest};

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub(super) fn complete_ready_normal_transfer(
        &mut self,
        transfer_mode: GbaSerialMode,
        machine_step_outcomes: &[GbaMachineStepOutcome],
    ) -> Result<bool, DolrusError> {
        let active_transfers = self.collect_active_normal_transfers(transfer_mode)?;
        if active_transfers
            .iter()
            .any(|(_, active_transfer)| !active_transfer.ready_to_finish())
        {
            return Ok(false);
        }

        match transfer_mode {
            GbaSerialMode::Normal8 => self.finish_ready_normal_8_transfer(active_transfers, machine_step_outcomes),
            GbaSerialMode::Normal32 => self.finish_ready_normal_32_transfer(active_transfers, machine_step_outcomes),
            GbaSerialMode::Multiplayer | GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => Err(DolrusError::new(
                "gba linked session attempted to finish a non-normal transfer through the normal coordination seam",
            )),
        }
    }

    fn collect_active_normal_transfers(
        &self,
        transfer_mode: GbaSerialMode,
    ) -> Result<Vec<(usize, GbaSerialTransferRequest)>, DolrusError> {
        let machine_count = self.machines.len();
        let mut active_transfers = Vec::with_capacity(machine_count);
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

    fn finish_ready_normal_8_transfer(
        &mut self,
        active_transfers: Vec<(usize, GbaSerialTransferRequest)>,
        machine_step_outcomes: &[GbaMachineStepOutcome],
    ) -> Result<bool, DolrusError> {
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
            let step_outcome = machine_step_outcomes.get(*machine_index).ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected a machine step outcome for machine {machine_index} while finishing a linked normal 8-bit transfer"
                ))
            })?;
            self.machine_mut(*machine_index)?
                .finish_serial_transfer_with_completion_timing(
                    GbaSerialTransferCompletion::Normal8 { received_value },
                    step_outcome
                        .serial_step_outcome()
                        .transfer_ready_post_event_cycle_count(),
                )?;
        }

        Ok(true)
    }

    fn finish_ready_normal_32_transfer(
        &mut self,
        active_transfers: Vec<(usize, GbaSerialTransferRequest)>,
        machine_step_outcomes: &[GbaMachineStepOutcome],
    ) -> Result<bool, DolrusError> {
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
            let step_outcome = machine_step_outcomes.get(*machine_index).ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected a machine step outcome for machine {machine_index} while finishing a linked normal 32-bit transfer"
                ))
            })?;
            self.machine_mut(*machine_index)?
                .finish_serial_transfer_with_completion_timing(
                    GbaSerialTransferCompletion::Normal32 { received_value },
                    step_outcome
                        .serial_step_outcome()
                        .transfer_ready_post_event_cycle_count(),
                )?;
        }

        Ok(true)
    }
}
