#[cfg(test)]
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind;

#[cfg(test)]
use super::runtime_window::GbaMachineLocalQuietWindowProof;

#[cfg(test)]
pub(super) const fn prepared_static_runtime_window_lease_stop_kind(
    quiet_window: GbaMachineLocalQuietWindowProof
) -> GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind {
    match quiet_window.stopping_reasons {
        Some(stopping_reasons) if stopping_reasons.contains_eventful_runtime_boundary() => {
            GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::HardwareObservableBoundary
        }
        Some(_) => GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::SchedulerDeadline,
        None => GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::RequestCap,
    }
}
