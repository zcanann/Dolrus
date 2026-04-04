use common_errors::DolrusError;
use emulation_gba_machine::GbaMachineStepOutcome;
use emulation_gba_serial::{GbaSerialMode, GbaSerialTransferRequest};

pub(super) fn validate_prepared_normal_transfer_request(
    machine_index: usize,
    transfer_mode: GbaSerialMode,
    prepared_active_transfer: GbaSerialTransferRequest,
    current_active_transfer: GbaSerialTransferRequest,
    machine_step_outcome: &GbaMachineStepOutcome,
) -> Result<(), DolrusError> {
    match (prepared_active_transfer, current_active_transfer) {
        (
            GbaSerialTransferRequest::Normal8 {
                send_data: prepared_send_data,
                remaining_cycle_count: prepared_remaining_cycle_count,
                total_cycle_count: prepared_total_cycle_count,
            },
            GbaSerialTransferRequest::Normal8 {
                send_data: current_send_data,
                remaining_cycle_count: current_remaining_cycle_count,
                total_cycle_count: current_total_cycle_count,
            },
        ) => validate_prepared_normal_transfer_payload(
            machine_index,
            transfer_mode,
            u32::from(prepared_send_data),
            u32::from(current_send_data),
            prepared_remaining_cycle_count,
            current_remaining_cycle_count,
            prepared_total_cycle_count,
            current_total_cycle_count,
            machine_step_outcome,
        ),
        (
            GbaSerialTransferRequest::Normal32 {
                send_data: prepared_send_data,
                remaining_cycle_count: prepared_remaining_cycle_count,
                total_cycle_count: prepared_total_cycle_count,
            },
            GbaSerialTransferRequest::Normal32 {
                send_data: current_send_data,
                remaining_cycle_count: current_remaining_cycle_count,
                total_cycle_count: current_total_cycle_count,
            },
        ) => validate_prepared_normal_transfer_payload(
            machine_index,
            transfer_mode,
            prepared_send_data,
            current_send_data,
            prepared_remaining_cycle_count,
            current_remaining_cycle_count,
            prepared_total_cycle_count,
            current_total_cycle_count,
            machine_step_outcome,
        ),
        _ => Err(DolrusError::new(format!(
            "gba linked session observed machine {machine_index} change its prepared {:?} transfer shape before the session owner completed it",
            transfer_mode
        ))),
    }
}

fn validate_prepared_normal_transfer_payload(
    machine_index: usize,
    transfer_mode: GbaSerialMode,
    prepared_send_data: u32,
    current_send_data: u32,
    prepared_remaining_cycle_count: u32,
    current_remaining_cycle_count: u32,
    prepared_total_cycle_count: u32,
    current_total_cycle_count: u32,
    machine_step_outcome: &GbaMachineStepOutcome,
) -> Result<(), DolrusError> {
    validate_prepared_normal_send_data(machine_index, transfer_mode, prepared_send_data, current_send_data)?;
    validate_prepared_normal_total_cycle_count(machine_index, transfer_mode, prepared_total_cycle_count, current_total_cycle_count)?;
    validate_prepared_normal_transfer_progress(
        machine_index,
        transfer_mode,
        prepared_remaining_cycle_count,
        current_remaining_cycle_count,
        machine_step_outcome,
    )
}

fn validate_prepared_normal_send_data(
    machine_index: usize,
    transfer_mode: GbaSerialMode,
    prepared_send_data: u32,
    current_send_data: u32,
) -> Result<(), DolrusError> {
    if current_send_data == prepared_send_data {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "gba linked session observed machine {machine_index} mutate its prepared {:?} send data from {prepared_send_data} to {current_send_data} before the session owner completed it",
        transfer_mode
    )))
}

fn validate_prepared_normal_total_cycle_count(
    machine_index: usize,
    transfer_mode: GbaSerialMode,
    prepared_total_cycle_count: u32,
    current_total_cycle_count: u32,
) -> Result<(), DolrusError> {
    if current_total_cycle_count == prepared_total_cycle_count {
        return Ok(());
    }

    Err(DolrusError::new(format!(
        "gba linked session observed machine {machine_index} mutate its prepared {:?} active transfer cycle count from {prepared_total_cycle_count} to {current_total_cycle_count} before the session owner completed it",
        transfer_mode
    )))
}

fn validate_prepared_normal_transfer_progress(
    machine_index: usize,
    transfer_mode: GbaSerialMode,
    prepared_remaining_cycle_count: u32,
    current_remaining_cycle_count: u32,
    machine_step_outcome: &GbaMachineStepOutcome,
) -> Result<(), DolrusError> {
    let serial_step_outcome = machine_step_outcome.serial_step_outcome();

    if serial_step_outcome.transfer_ready_to_finish() {
        if !serial_step_outcome.advanced_transfer() || current_remaining_cycle_count != 0 {
            return Err(DolrusError::new(format!(
                "gba linked session observed machine {machine_index} expose inconsistent prepared {:?} completion progress: remaining cycle count changed from {prepared_remaining_cycle_count} to {current_remaining_cycle_count} while the local serial step reported {:?}",
                transfer_mode, serial_step_outcome
            )));
        }

        return Ok(());
    }

    if serial_step_outcome.advanced_transfer() {
        if current_remaining_cycle_count == 0 || current_remaining_cycle_count >= prepared_remaining_cycle_count {
            return Err(DolrusError::new(format!(
                "gba linked session observed machine {machine_index} expose inconsistent prepared {:?} countdown progress: remaining cycle count changed from {prepared_remaining_cycle_count} to {current_remaining_cycle_count} while the local serial step reported {:?}",
                transfer_mode, serial_step_outcome
            )));
        }

        return Ok(());
    }

    if current_remaining_cycle_count != prepared_remaining_cycle_count {
        return Err(DolrusError::new(format!(
            "gba linked session observed machine {machine_index} mutate its prepared {:?} remaining cycle count from {prepared_remaining_cycle_count} to {current_remaining_cycle_count} without the local serial step advancing it",
            transfer_mode
        )));
    }

    Ok(())
}
