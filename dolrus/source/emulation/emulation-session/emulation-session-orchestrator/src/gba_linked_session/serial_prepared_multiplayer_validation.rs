use common_errors::DolrusError;
use emulation_gba_serial::GbaSerialPortState;

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub(super) fn validate_prepared_multiplayer_transfer_state(
        &self,
        prepared_serial_port_states: &[GbaSerialPortState],
    ) -> Result<(), DolrusError> {
        let current_serial_port_states = self.collect_serial_port_states()?;
        if prepared_serial_port_states.len() != current_serial_port_states.len() {
            return Err(DolrusError::new(format!(
                "gba linked session prepared {} multiplayer serial states but found {} while validating pre-coordination ownership",
                prepared_serial_port_states.len(),
                current_serial_port_states.len()
            )));
        }

        for (machine_index, (prepared_serial_port_state, current_serial_port_state)) in prepared_serial_port_states
            .iter()
            .zip(current_serial_port_states.iter())
            .enumerate()
        {
            if current_serial_port_state.mode() != prepared_serial_port_state.mode() {
                return Err(DolrusError::new(format!(
                    "gba linked session observed machine {machine_index} switch serial mode from {:?} to {:?} after multiplayer coordination was prepared but before the session owner advanced it",
                    prepared_serial_port_state.mode(),
                    current_serial_port_state.mode()
                )));
            }

            match (prepared_serial_port_state.active_transfer(), current_serial_port_state.active_transfer()) {
                (Some(prepared_active_transfer), Some(current_active_transfer)) => {
                    if current_active_transfer != prepared_active_transfer {
                        return Err(DolrusError::new(format!(
                            "gba linked session observed machine {machine_index} mutate its prepared Multiplayer transfer from {:?} to {:?} before the session owner coordinated it",
                            prepared_active_transfer, current_active_transfer
                        )));
                    }

                    let prepared_transfer_generation = prepared_serial_port_state.active_transfer_generation().ok_or_else(|| {
                        DolrusError::new(format!(
                            "gba linked session expected machine {machine_index} to expose a transfer generation while preparing multiplayer coordination state"
                        ))
                    })?;
                    let current_transfer_generation = current_serial_port_state.active_transfer_generation().ok_or_else(|| {
                        DolrusError::new(format!(
                            "gba linked session expected machine {machine_index} to expose a transfer generation while validating prepared multiplayer coordination state"
                        ))
                    })?;
                    if current_transfer_generation != prepared_transfer_generation {
                        return Err(DolrusError::new(format!(
                            "gba linked session observed machine {machine_index} locally restart its prepared Multiplayer transfer before the session owner coordinated it"
                        )));
                    }

                    let prepared_transfer_cycle_count = prepared_serial_port_state
                        .configured_transfer_cycle_count()
                        .ok_or_else(|| {
                            DolrusError::new(format!(
                                "gba linked session expected machine {machine_index} to expose multiplayer transfer timing while preparing coordination state"
                            ))
                        })?;
                    let current_transfer_cycle_count = current_serial_port_state
                        .configured_transfer_cycle_count()
                        .ok_or_else(|| {
                            DolrusError::new(format!(
                                "gba linked session expected machine {machine_index} to expose multiplayer transfer timing while validating prepared coordination state"
                            ))
                        })?;
                    if current_transfer_cycle_count != prepared_transfer_cycle_count {
                        return Err(DolrusError::new(format!(
                            "gba linked session observed machine {machine_index} mutate its prepared Multiplayer transfer cycle count from {prepared_transfer_cycle_count} to {current_transfer_cycle_count} before the session owner coordinated it"
                        )));
                    }
                }
                (Some(_), None) => {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} clear its prepared Multiplayer transfer before the session owner coordinated it"
                    )));
                }
                (None, Some(current_active_transfer)) => {
                    return Err(DolrusError::new(format!(
                        "gba linked session observed machine {machine_index} locally start a {:?} transfer before the session owner propagated it",
                        current_active_transfer.mode()
                    )));
                }
                (None, None) => {}
            }
        }

        Ok(())
    }
}
