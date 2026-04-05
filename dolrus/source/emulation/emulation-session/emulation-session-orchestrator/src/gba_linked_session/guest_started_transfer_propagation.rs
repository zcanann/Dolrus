use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineStepOutcome;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferRequest};

use crate::{GbaMultiplayerLinkStepOutcome, GbaNormalLinkStepOutcome};

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub(super) fn coordinate_guest_started_serial_transfer_after_machine_step(
        &mut self,
        machine_step_outcomes: &[GbaMachineStepOutcome],
        multiplayer_link_step_outcome: &mut GbaMultiplayerLinkStepOutcome,
        normal_link_step_outcome: &mut GbaNormalLinkStepOutcome,
    ) -> Result<(), DolrusError> {
        let post_step_serial_port_states = self.collect_serial_port_states()?;
        let active_transfers = post_step_serial_port_states
            .iter()
            .enumerate()
            .filter_map(|(machine_index, serial_port_state)| {
                serial_port_state
                    .active_transfer()
                    .map(|active_transfer| (machine_index, active_transfer))
            })
            .collect::<Vec<_>>();
        if active_transfers.is_empty() {
            return Ok(());
        }

        let active_transfer_mode = active_transfers[0].1.mode();
        for (machine_index, active_transfer) in active_transfers.iter().copied() {
            if active_transfer.mode() != active_transfer_mode {
                return Err(DolrusError::new(format!(
                    "gba linked session observed mixed active serial modes after machine stepping: machine {machine_index} reported {:?}, but the active transfer mode is {:?}",
                    active_transfer.mode(),
                    active_transfer_mode
                )));
            }
        }
        if !post_step_serial_port_states
            .iter()
            .all(|serial_port_state| serial_port_state.mode() == active_transfer_mode)
        {
            return Ok(());
        }

        match active_transfer_mode {
            GbaSerialMode::Multiplayer => {
                self.propagate_guest_started_multiplayer_transfer(&post_step_serial_port_states, &active_transfers)?;
                multiplayer_link_step_outcome.record_propagated_master_transfer_start();
                Ok(())
            }
            GbaSerialMode::Normal8 | GbaSerialMode::Normal32 => {
                self.propagate_guest_started_normal_transfer(active_transfer_mode, &post_step_serial_port_states, &active_transfers, machine_step_outcomes)?;
                normal_link_step_outcome.record_propagated_primary_transfer_start();
                Ok(())
            }
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => Err(DolrusError::new(format!(
                "gba linked session cannot coordinate active serial mode {:?} after machine stepping",
                active_transfer_mode
            ))),
        }
    }

    fn propagate_guest_started_multiplayer_transfer(
        &mut self,
        serial_port_states: &[GbaSerialPortState],
        active_transfers: &[(usize, GbaSerialTransferRequest)],
    ) -> Result<(), DolrusError> {
        let machine_count = self.machines.len();
        self.validate_multiplayer_topology(
            serial_port_states,
            "after machine 0 started a multiplayer transfer during machine stepping",
            "after machine 0 started a multiplayer transfer during machine stepping",
        )?;

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != GbaSerialMode::Multiplayer {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to be configured for multiplayer mode after machine 0 started a multiplayer transfer, but found {:?}",
                    serial_port_state.mode()
                )));
            }
        }

        if active_transfers.len() != 1 {
            return Err(DolrusError::new(format!(
                "gba linked session observed {} active multiplayer transfers across {machine_count} attached machines after machine stepping; expected only machine 0 to be active before session propagation",
                active_transfers.len()
            )));
        }

        let (active_machine_index, master_transfer) = active_transfers[0];
        let GbaSerialTransferRequest::Multiplayer {
            remaining_cycle_count,
            total_cycle_count,
            ..
        } = master_transfer
        else {
            return Err(DolrusError::new(
                "gba linked session attempted to propagate a non-multiplayer guest-started transfer through the multiplayer seam",
            ));
        };
        if active_machine_index != 0 {
            return Err(DolrusError::new(format!(
                "gba linked session cannot propagate a multiplayer transfer after machine stepping because machine {active_machine_index} became active before machine 0"
            )));
        }
        if remaining_cycle_count == 0 {
            return Err(DolrusError::new(
                "gba linked session cannot propagate a multiplayer transfer after machine 0 completed its countdown within the same machine step",
            ));
        }

        let elapsed_transfer_cycle_count = total_cycle_count - remaining_cycle_count;

        for secondary_machine_index in 1..machine_count {
            self.machine_mut(secondary_machine_index)?
                .activate_secondary_multiplayer_transfer_with_cycle_count(total_cycle_count)?;
            if elapsed_transfer_cycle_count != 0 {
                self.machine_mut(secondary_machine_index)?
                    .advance_serial_transfer_cycles(elapsed_transfer_cycle_count);
            }
        }

        self.validate_guest_started_transfer_alignment(GbaSerialMode::Multiplayer, total_cycle_count, remaining_cycle_count)
    }

    fn propagate_guest_started_normal_transfer(
        &mut self,
        transfer_mode: GbaSerialMode,
        serial_port_states: &[GbaSerialPortState],
        active_transfers: &[(usize, GbaSerialTransferRequest)],
        _machine_step_outcomes: &[GbaMachineStepOutcome],
    ) -> Result<(), DolrusError> {
        let machine_count = self.machines.len();
        if machine_count < 2 {
            return Err(DolrusError::new(
                "gba linked session cannot coordinate a normal serial transfer with fewer than two attached machines",
            ));
        }

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != transfer_mode {
                return Err(DolrusError::new(format!(
                    "gba linked session cannot propagate a guest-started {:?} transfer because machine {machine_index} is configured for {:?}",
                    transfer_mode,
                    serial_port_state.mode()
                )));
            }
        }

        if active_transfers.len() != 1 {
            let unexpected_machine_index = active_transfers
                .iter()
                .find(|(machine_index, _)| *machine_index != 0)
                .map(|(machine_index, _)| *machine_index)
                .unwrap_or(1);
            return Err(DolrusError::new(format!(
                "gba linked session observed machine {unexpected_machine_index} locally start a {:?} transfer before the session owner propagated it",
                transfer_mode
            )));
        }

        let (active_machine_index, primary_transfer) = active_transfers[0];
        if active_machine_index != 0 {
            return Err(DolrusError::new(format!(
                "gba linked session cannot propagate a linked {:?} transfer after machine stepping because machine {active_machine_index} became active before machine 0",
                transfer_mode
            )));
        }

        let (remaining_cycle_count, total_cycle_count) = match primary_transfer {
            GbaSerialTransferRequest::Normal8 {
                remaining_cycle_count,
                total_cycle_count,
                ..
            }
            | GbaSerialTransferRequest::Normal32 {
                remaining_cycle_count,
                total_cycle_count,
                ..
            } => (remaining_cycle_count, total_cycle_count),
            GbaSerialTransferRequest::Multiplayer { .. } => {
                return Err(DolrusError::new(
                    "gba linked session attempted to propagate a multiplayer transfer through the linked normal serial seam",
                ));
            }
        };
        if remaining_cycle_count == 0 {
            return Err(DolrusError::new(format!(
                "gba linked session cannot propagate a linked {:?} transfer after machine 0 completed its countdown within the same machine step",
                transfer_mode
            )));
        }

        let elapsed_transfer_cycle_count = total_cycle_count - remaining_cycle_count;

        for secondary_machine_index in 1..machine_count {
            self.machine_mut(secondary_machine_index)?
                .activate_secondary_normal_transfer(total_cycle_count)?;
            if elapsed_transfer_cycle_count != 0 {
                self.machine_mut(secondary_machine_index)?
                    .advance_serial_transfer_cycles(elapsed_transfer_cycle_count);
            }
        }

        self.validate_guest_started_transfer_alignment(transfer_mode, total_cycle_count, remaining_cycle_count)?;
        Ok(())
    }

    fn validate_guest_started_transfer_alignment(
        &self,
        transfer_mode: GbaSerialMode,
        expected_total_cycle_count: u32,
        expected_remaining_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        for (machine_index, machine) in self.machines.iter().enumerate() {
            let current_active_transfer = machine.active_serial_transfer()?.ok_or_else(|| {
                DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose an active {:?} transfer after guest-start propagation",
                    transfer_mode
                ))
            })?;
            if current_active_transfer.mode() != transfer_mode {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose an active {:?} transfer after guest-start propagation, but found {:?}",
                    transfer_mode,
                    current_active_transfer.mode()
                )));
            }
            if current_active_transfer.total_cycle_count() != expected_total_cycle_count {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose {:?} total cycle count {expected_total_cycle_count} after guest-start propagation, but found {}",
                    transfer_mode,
                    current_active_transfer.total_cycle_count()
                )));
            }
            if current_active_transfer.remaining_cycle_count() != expected_remaining_cycle_count {
                return Err(DolrusError::new(format!(
                    "gba linked session expected machine {machine_index} to expose {:?} remaining cycle count {expected_remaining_cycle_count} after guest-start propagation, but found {}",
                    transfer_mode,
                    current_active_transfer.remaining_cycle_count()
                )));
            }
        }

        Ok(())
    }
}
