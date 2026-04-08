use common_errors::DolrusError;
use emulation_gba_serial::{GbaSerialMode, GbaSerialTransferRequest};

#[derive(Debug)]
pub(super) struct GbaSerialTransferAlignmentContext {
    missing_transfer_phase: Option<String>,
    mode_alignment_phase: Option<String>,
    total_cycle_count_phase: Option<String>,
    total_cycle_count_label: &'static str,
    remaining_cycle_count_phase: Option<String>,
}

impl GbaSerialTransferAlignmentContext {
    pub(super) fn after_guest_started_propagation() -> Self {
        let phase = Some("after guest-start propagation".to_owned());
        Self {
            missing_transfer_phase: phase.clone(),
            mode_alignment_phase: phase.clone(),
            total_cycle_count_phase: phase.clone(),
            total_cycle_count_label: "total cycle count",
            remaining_cycle_count_phase: phase,
        }
    }

    pub(super) fn already_active() -> Self {
        Self {
            missing_transfer_phase: None,
            mode_alignment_phase: None,
            total_cycle_count_phase: None,
            total_cycle_count_label: "transfer cycle count",
            remaining_cycle_count_phase: None,
        }
    }
}

fn phase_suffix(phase: Option<&str>) -> String {
    phase.map(|phase| format!(" {phase}")).unwrap_or_default()
}

pub(super) fn validate_active_transfer_alignment(
    machine_index: usize,
    current_active_transfer: Option<GbaSerialTransferRequest>,
    expected_transfer_mode: GbaSerialMode,
    expected_total_cycle_count: u32,
    expected_remaining_cycle_count: u32,
    context: &GbaSerialTransferAlignmentContext,
) -> Result<(), DolrusError> {
    let Some(current_active_transfer) = current_active_transfer else {
        return Err(DolrusError::new(format!(
            "gba linked session expected machine {machine_index} to expose an active {:?} transfer{}",
            expected_transfer_mode,
            phase_suffix(context.missing_transfer_phase.as_deref())
        )));
    };

    if current_active_transfer.mode() != expected_transfer_mode {
        return Err(DolrusError::new(format!(
            "gba linked session expected machine {machine_index} to expose an active {:?} transfer{}, but found {:?}",
            expected_transfer_mode,
            phase_suffix(context.mode_alignment_phase.as_deref()),
            current_active_transfer.mode()
        )));
    }

    let current_total_cycle_count = current_active_transfer.total_cycle_count();
    if current_total_cycle_count != expected_total_cycle_count {
        return Err(DolrusError::new(format!(
            "gba linked session expected machine {machine_index} to expose {:?} {} {expected_total_cycle_count}{}, but found {current_total_cycle_count}",
            expected_transfer_mode,
            context.total_cycle_count_label,
            phase_suffix(context.total_cycle_count_phase.as_deref())
        )));
    }

    let current_remaining_cycle_count = current_active_transfer.remaining_cycle_count();
    if current_remaining_cycle_count != expected_remaining_cycle_count {
        return Err(DolrusError::new(format!(
            "gba linked session expected machine {machine_index} to expose {:?} remaining cycle count {expected_remaining_cycle_count}{}, but found {current_remaining_cycle_count}",
            expected_transfer_mode,
            phase_suffix(context.remaining_cycle_count_phase.as_deref())
        )));
    }

    Ok(())
}
