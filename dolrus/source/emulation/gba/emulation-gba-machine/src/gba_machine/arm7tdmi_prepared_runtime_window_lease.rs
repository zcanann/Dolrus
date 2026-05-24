#[cfg(test)]
use super::arm7tdmi_effect_block::GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedRuntimeWindowLease {
    cycle_budget: u32,
    #[cfg(test)]
    executable_region_generation: u32,
    #[cfg(test)]
    stop_kind: GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind,
}

impl Default for GbaMachineArm7tdmiPreparedRuntimeWindowLease {
    fn default() -> Self {
        Self {
            cycle_budget: 0,
            #[cfg(test)]
            executable_region_generation: GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION,
            #[cfg(test)]
            stop_kind: GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::default(),
        }
    }
}

impl GbaMachineArm7tdmiPreparedRuntimeWindowLease {
    #[cfg(test)]
    pub(crate) const fn new(
        cycle_budget: u32,
        executable_region_generation: u32,
        stop_kind: GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind,
    ) -> Self {
        Self {
            cycle_budget,
            #[cfg(test)]
            executable_region_generation,
            #[cfg(test)]
            stop_kind,
        }
    }

    pub(crate) const fn for_static_region(cycle_budget: u32) -> Self {
        Self {
            cycle_budget,
            #[cfg(test)]
            executable_region_generation: GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION,
            #[cfg(test)]
            stop_kind: GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::Unknown,
        }
    }

    #[cfg(test)]
    pub(crate) const fn for_static_region_with_stop_kind(
        cycle_budget: u32,
        stop_kind: GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind,
    ) -> Self {
        Self::new(cycle_budget, GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION, stop_kind)
    }

    pub(crate) const fn cycle_budget(&self) -> u32 {
        self.cycle_budget
    }

    #[cfg(test)]
    pub(crate) const fn executable_region_generation(&self) -> u32 {
        self.executable_region_generation
    }

    #[cfg(test)]
    pub(crate) const fn stop_kind(&self) -> GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind {
        self.stop_kind
    }

    pub(crate) const fn has_cycle_budget(&self) -> bool {
        self.cycle_budget != 0
    }

    pub(crate) const fn with_cycle_budget(
        &self,
        cycle_budget: u32,
    ) -> Self {
        Self {
            cycle_budget,
            #[cfg(test)]
            executable_region_generation: self.executable_region_generation,
            #[cfg(test)]
            stop_kind: self.stop_kind,
        }
    }

    #[cfg(any(test, debug_assertions))]
    pub(crate) const fn allows_cycle_count(
        &self,
        cycle_count: u32,
    ) -> bool {
        cycle_count <= self.cycle_budget
    }
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind {
    #[default]
    Unknown,
    RequestCap,
    SchedulerDeadline,
    HardwareObservableBoundary,
}

#[cfg(test)]
mod tests {
    use super::{GbaMachineArm7tdmiPreparedRuntimeWindowLease, GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind};
    use crate::gba_machine::arm7tdmi_effect_block::GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION;

    #[test]
    fn static_runtime_window_lease_is_compact_budget_guard() {
        let lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(17);

        assert_eq!(lease.cycle_budget(), 17);
        assert_eq!(lease.executable_region_generation(), GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION);
        assert_eq!(lease.stop_kind(), GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::Unknown);
        assert!(lease.has_cycle_budget());
        assert!(lease.allows_cycle_count(17));
        assert!(!lease.allows_cycle_count(18));
        assert_eq!(lease.with_cycle_budget(9).cycle_budget(), 9);
        assert_eq!(
            lease.with_cycle_budget(9).executable_region_generation(),
            GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION
        );
    }

    #[test]
    fn empty_runtime_window_lease_rejects_nonzero_execution() {
        let lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::default();

        assert!(!lease.has_cycle_budget());
        assert!(lease.allows_cycle_count(0));
        assert!(!lease.allows_cycle_count(1));
    }

    #[test]
    fn static_runtime_window_lease_can_record_stop_kind() {
        let lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region_with_stop_kind(
            29,
            GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::HardwareObservableBoundary,
        );

        assert_eq!(
            lease.stop_kind(),
            GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::HardwareObservableBoundary
        );
    }
}
