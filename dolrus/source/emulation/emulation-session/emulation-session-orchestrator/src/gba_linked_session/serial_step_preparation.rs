use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialMode, GbaSerialPortState, GbaSerialTransferRequest};

use crate::GbaLinkedSessionMachineVec;

use super::{
    GbaLinkedSession, GbaLinkedSessionSerialStepPlan,
    serial_transfer_alignment::{GbaSerialTransferAlignmentContext, validate_active_transfer_alignment},
};

impl GbaLinkedSession {
    pub(super) fn prepare_serial_step(
        &mut self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<GbaLinkedSessionSerialStepPlan, DolrusError> {
        let Some(active_transfer_scan) = self.collect_active_serial_transfers(serial_port_states, "while stepping", "active transfer mode")? else {
            return Ok(GbaLinkedSessionSerialStepPlan::None);
        };
        let active_transfer_mode = active_transfer_scan.transfer_mode;
        let active_transfers = active_transfer_scan.active_transfers;

        match active_transfers[0].1 {
            GbaSerialTransferRequest::Multiplayer { .. } => self.prepare_multiplayer_step(serial_port_states),
            GbaSerialTransferRequest::Normal8 { .. } | GbaSerialTransferRequest::Normal32 { .. } => {
                self.prepare_normal_transfer_step(active_transfer_mode, serial_port_states, &active_transfers)
            }
        }
    }

    fn prepare_multiplayer_step(
        &self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<GbaLinkedSessionSerialStepPlan, DolrusError> {
        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.transfer_in_progress() {
                continue;
            }
            if serial_port_state.mode() != GbaSerialMode::Multiplayer {
                return Err(DolrusError::new(format!(
                    "gba linked session cannot coordinate an active multiplayer transfer because machine {machine_index} is configured for {:?}",
                    serial_port_state.mode()
                )));
            }
        }
        if serial_port_states
            .iter()
            .all(|serial_port_state| serial_port_state.active_transfer().is_some())
        {
            self.validate_already_active_multiplayer_topology(serial_port_states)?;
        }

        Ok(GbaLinkedSessionSerialStepPlan::Multiplayer {
            prepared_serial_port_states: serial_port_states
                .iter()
                .cloned()
                .collect::<GbaLinkedSessionMachineVec<_>>(),
        })
    }

    fn validate_already_active_multiplayer_topology(
        &self,
        serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        self.validate_multiplayer_topology(
            serial_port_states,
            "while coordinating already-active multiplayer transfers",
            "while coordinating already-active multiplayer transfers",
        )
    }

    fn prepare_normal_transfer_step(
        &mut self,
        active_transfer_mode: GbaSerialMode,
        serial_port_states: &[GbaSerialPortState],
        active_transfers: &[(usize, GbaSerialTransferRequest)],
    ) -> Result<GbaLinkedSessionSerialStepPlan, DolrusError> {
        let machine_count = self.machines.len();
        if machine_count < 2 {
            return Ok(GbaLinkedSessionSerialStepPlan::Normal {
                prepared_serial_port_states: serial_port_states
                    .iter()
                    .cloned()
                    .collect::<GbaLinkedSessionMachineVec<_>>(),
                transfer_mode: active_transfer_mode,
                propagated_primary_transfer_start: false,
            });
        }

        for (machine_index, serial_port_state) in serial_port_states.iter().enumerate() {
            if serial_port_state.mode() != active_transfer_mode {
                return Err(DolrusError::new(format!(
                    "gba linked session cannot coordinate an active {:?} transfer because machine {machine_index} is configured for {:?}",
                    active_transfer_mode,
                    serial_port_state.mode()
                )));
            }
        }

        let Some((_, primary_transfer)) = active_transfers
            .iter()
            .find(|(machine_index, _)| *machine_index == 0)
            .copied()
        else {
            let secondary_machine_index = active_transfers[0].0;
            return Err(DolrusError::new(format!(
                "gba linked session cannot propagate a linked {:?} transfer because machine {secondary_machine_index} became active before machine 0",
                active_transfer_mode
            )));
        };

        if active_transfers.len() == 1 {
            if primary_transfer.remaining_cycle_count() != primary_transfer.total_cycle_count() {
                return Err(DolrusError::new(format!(
                    "gba linked session cannot propagate a linked {:?} transfer start after machine 0 has already advanced its countdown",
                    active_transfer_mode
                )));
            }

            self.activate_secondary_normal_transfers_with_elapsed(primary_transfer.total_cycle_count(), 0)?;

            let prepared_serial_port_states = self.collect_serial_port_states()?;
            return Ok(GbaLinkedSessionSerialStepPlan::Normal {
                prepared_serial_port_states,
                transfer_mode: active_transfer_mode,
                propagated_primary_transfer_start: true,
            });
        }

        if active_transfers.len() != machine_count {
            return Err(DolrusError::new(format!(
                "gba linked session observed {} active {:?} transfers across {machine_count} attached machines; expected either only machine 0 to be active before propagation or all machines to be active after propagation",
                active_transfers.len(),
                active_transfer_mode
            )));
        }

        let alignment_context = GbaSerialTransferAlignmentContext::already_active();
        for (machine_index, active_transfer) in active_transfers.iter().copied() {
            validate_active_transfer_alignment(
                machine_index,
                Some(active_transfer),
                active_transfer_mode,
                primary_transfer.total_cycle_count(),
                primary_transfer.remaining_cycle_count(),
                &alignment_context,
            )?;
        }

        Ok(GbaLinkedSessionSerialStepPlan::Normal {
            prepared_serial_port_states: serial_port_states
                .iter()
                .cloned()
                .collect::<GbaLinkedSessionMachineVec<_>>(),
            transfer_mode: active_transfer_mode,
            propagated_primary_transfer_start: false,
        })
    }
}
