use common_errors::DolrusError;

use super::GbaMachine;
use super::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;
use super::arm7tdmi_standard_execution_source::GbaMachineArm7tdmiStandardExecutionSource;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedExecutionGuard {
    entry_source: GbaMachineArm7tdmiStandardExecutionSource,
    executable_region_generation: u32,
    requirements: GbaMachineArm7tdmiPreparedExecutionGuardRequirements,
}

impl GbaMachineArm7tdmiPreparedExecutionGuard {
    pub(super) const fn from_static_entry_contract(
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        executable_region_generation: u32,
    ) -> Self {
        let requirements = if entry_contract.requires_current_execution_source_validation() {
            GbaMachineArm7tdmiPreparedExecutionGuardRequirements::static_entry()
        } else {
            GbaMachineArm7tdmiPreparedExecutionGuardRequirements::trusted_static_entry_source()
        };
        Self {
            entry_source: GbaMachineArm7tdmiStandardExecutionSource::new(entry_contract.instruction_address(), entry_contract.execution_mode()),
            executable_region_generation,
            requirements,
        }
    }

    pub(super) fn allows_prepared_execution(
        self,
        machine: &GbaMachine,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Result<bool, DolrusError> {
        let current_source = if self.requirements.requires_entry_source() {
            machine.standard_arm7tdmi_execution_source_for_current_execution()?
        } else {
            self.entry_source
        };
        Ok(matches!(
            self.evaluate(current_source, runtime_window_lease),
            GbaMachineArm7tdmiPreparedExecutionGuardResult::Allowed
        ))
    }

    fn evaluate(
        self,
        current_source: GbaMachineArm7tdmiStandardExecutionSource,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> GbaMachineArm7tdmiPreparedExecutionGuardResult {
        if self.requirements.requires_open_runtime_window() && !runtime_window_lease.has_cycle_budget() {
            return GbaMachineArm7tdmiPreparedExecutionGuardResult::Rejected(GbaMachineArm7tdmiPreparedExecutionGuardRejection::RuntimeWindowClosed);
        }

        if self.requirements.requires_entry_source() && current_source != self.entry_source {
            return GbaMachineArm7tdmiPreparedExecutionGuardResult::Rejected(GbaMachineArm7tdmiPreparedExecutionGuardRejection::EntrySourceChanged);
        }

        if self.requirements.requires_executable_region_generation() && runtime_window_lease.executable_region_generation() != self.executable_region_generation
        {
            return GbaMachineArm7tdmiPreparedExecutionGuardResult::Rejected(
                GbaMachineArm7tdmiPreparedExecutionGuardRejection::ExecutableRegionGenerationChanged,
            );
        }

        GbaMachineArm7tdmiPreparedExecutionGuardResult::Allowed
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPreparedExecutionGuardRequirements {
    bitmask: u8,
}

impl GbaMachineArm7tdmiPreparedExecutionGuardRequirements {
    const ENTRY_SOURCE_BIT: u8 = 1 << 0;
    const EXECUTABLE_REGION_GENERATION_BIT: u8 = 1 << 1;
    const OPEN_RUNTIME_WINDOW_BIT: u8 = 1 << 2;

    const fn static_entry() -> Self {
        Self {
            bitmask: Self::ENTRY_SOURCE_BIT | Self::EXECUTABLE_REGION_GENERATION_BIT | Self::OPEN_RUNTIME_WINDOW_BIT,
        }
    }

    const fn trusted_static_entry_source() -> Self {
        Self {
            bitmask: Self::EXECUTABLE_REGION_GENERATION_BIT | Self::OPEN_RUNTIME_WINDOW_BIT,
        }
    }

    const fn requires_entry_source(self) -> bool {
        self.bitmask & Self::ENTRY_SOURCE_BIT != 0
    }

    const fn requires_executable_region_generation(self) -> bool {
        self.bitmask & Self::EXECUTABLE_REGION_GENERATION_BIT != 0
    }

    const fn requires_open_runtime_window(self) -> bool {
        self.bitmask & Self::OPEN_RUNTIME_WINDOW_BIT != 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiPreparedExecutionGuardResult {
    Allowed,
    Rejected(GbaMachineArm7tdmiPreparedExecutionGuardRejection),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiPreparedExecutionGuardRejection {
    EntrySourceChanged,
    ExecutableRegionGenerationChanged,
    RuntimeWindowClosed,
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;

    use super::{GbaMachineArm7tdmiPreparedExecutionGuard, GbaMachineArm7tdmiPreparedExecutionGuardRejection, GbaMachineArm7tdmiPreparedExecutionGuardResult};
    use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::{
        GbaMachineArm7tdmiPreparedRuntimeWindowLease, GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind,
    };
    use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
        GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract,
        GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract,
    };
    use crate::gba_machine::arm7tdmi_standard_execution_source::GbaMachineArm7tdmiStandardExecutionSource;

    #[test]
    fn static_entry_guard_accepts_matching_source_generation_and_open_window() {
        let lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(9);
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0100, ArmExecutionMode::Thumb, 9, 3, 0x0800_0106);
        let guard = GbaMachineArm7tdmiPreparedExecutionGuard::from_static_entry_contract(entry_contract, lease.executable_region_generation());

        assert_eq!(
            guard.evaluate(GbaMachineArm7tdmiStandardExecutionSource::new(0x0800_0100, ArmExecutionMode::Thumb), lease),
            GbaMachineArm7tdmiPreparedExecutionGuardResult::Allowed
        );
    }

    #[test]
    fn static_entry_guard_rejects_entry_source_changes() {
        let lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(9);
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0100, ArmExecutionMode::Thumb, 9, 3, 0x0800_0106);
        let guard = GbaMachineArm7tdmiPreparedExecutionGuard::from_static_entry_contract(entry_contract, lease.executable_region_generation());

        assert_eq!(
            guard.evaluate(GbaMachineArm7tdmiStandardExecutionSource::new(0x0800_0102, ArmExecutionMode::Thumb), lease),
            GbaMachineArm7tdmiPreparedExecutionGuardResult::Rejected(GbaMachineArm7tdmiPreparedExecutionGuardRejection::EntrySourceChanged)
        );
    }

    #[test]
    fn trusted_span_fallthrough_guard_skips_entry_source_check_but_keeps_generation_and_window() {
        let lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(9);
        let prepared_static_source =
            GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new(0x0800_0100, ArmExecutionMode::Thumb, common_types::ArenaHandle::dummy());
        let guard = GbaMachineArm7tdmiPreparedExecutionGuard::from_static_entry_contract(
            GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract::new_with_source_and_descriptor_instruction_count_and_trusted_span_fallthrough_entry_source(
                crate::gba_machine::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
                prepared_static_source,
                crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiExecutionBlock::default(),
                lease,
                3,
                3,
                0x0800_0108,
            )
            .entry_contract(),
            lease.executable_region_generation(),
        );

        assert_eq!(
            guard.evaluate(GbaMachineArm7tdmiStandardExecutionSource::new(0x0800_0200, ArmExecutionMode::Thumb), lease),
            GbaMachineArm7tdmiPreparedExecutionGuardResult::Allowed
        );
        assert_eq!(
            guard.evaluate(
                GbaMachineArm7tdmiStandardExecutionSource::new(0x0800_0200, ArmExecutionMode::Thumb),
                GbaMachineArm7tdmiPreparedRuntimeWindowLease::default()
            ),
            GbaMachineArm7tdmiPreparedExecutionGuardResult::Rejected(GbaMachineArm7tdmiPreparedExecutionGuardRejection::RuntimeWindowClosed)
        );
    }

    #[test]
    fn static_entry_guard_rejects_closed_runtime_windows() {
        let lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(9);
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0100, ArmExecutionMode::Thumb, 9, 3, 0x0800_0106);
        let guard = GbaMachineArm7tdmiPreparedExecutionGuard::from_static_entry_contract(entry_contract, lease.executable_region_generation());

        assert_eq!(
            guard.evaluate(
                GbaMachineArm7tdmiStandardExecutionSource::new(0x0800_0100, ArmExecutionMode::Thumb),
                GbaMachineArm7tdmiPreparedRuntimeWindowLease::default()
            ),
            GbaMachineArm7tdmiPreparedExecutionGuardResult::Rejected(GbaMachineArm7tdmiPreparedExecutionGuardRejection::RuntimeWindowClosed)
        );
    }

    #[test]
    fn static_entry_guard_rejects_executable_generation_changes() {
        let lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::new(9, 7, GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::RequestCap);
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0100, ArmExecutionMode::Thumb, 9, 3, 0x0800_0106);
        let guard = GbaMachineArm7tdmiPreparedExecutionGuard::from_static_entry_contract(entry_contract, lease.executable_region_generation());
        let changed_generation_lease =
            GbaMachineArm7tdmiPreparedRuntimeWindowLease::new(9, 8, GbaMachineArm7tdmiPreparedRuntimeWindowLeaseStopKind::RequestCap);

        assert_eq!(
            guard.evaluate(
                GbaMachineArm7tdmiStandardExecutionSource::new(0x0800_0100, ArmExecutionMode::Thumb),
                changed_generation_lease
            ),
            GbaMachineArm7tdmiPreparedExecutionGuardResult::Rejected(GbaMachineArm7tdmiPreparedExecutionGuardRejection::ExecutableRegionGenerationChanged)
        );
    }
}
