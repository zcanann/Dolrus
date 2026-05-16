#[cfg(test)]
use common_errors::DolrusError;

#[cfg(test)]
use super::GbaMachine;
use super::arm7tdmi_prepared_execution_block::{
    GbaMachineArm7tdmiPreparedExecutionBlock, GbaMachineArm7tdmiPreparedExecutionBlockExitKind, GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition,
};
use super::arm7tdmi_prepared_execution_guard::GbaMachineArm7tdmiPreparedExecutionGuard;
#[cfg(test)]
use super::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedExecutionImageEntry {
    backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    execution_block_descriptor: GbaMachineArm7tdmiPreparedExecutionBlock,
    execution_guard: GbaMachineArm7tdmiPreparedExecutionGuard,
}

impl GbaMachineArm7tdmiPreparedExecutionImageEntry {
    #[cfg(test)]
    pub(super) const fn from_static_entry_contract(
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        executable_region_generation: u32,
        exit_kind: GbaMachineArm7tdmiPreparedExecutionBlockExitKind,
        fallback_condition: GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition,
    ) -> Self {
        Self::from_static_entry_contract_with_descriptor_instruction_count(
            backend_kind,
            entry_contract,
            executable_region_generation,
            entry_contract.op_count(),
            exit_kind,
            fallback_condition,
        )
    }

    pub(super) const fn from_static_entry_contract_with_descriptor_instruction_count(
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        executable_region_generation: u32,
        descriptor_instruction_count: u16,
        exit_kind: GbaMachineArm7tdmiPreparedExecutionBlockExitKind,
        fallback_condition: GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition,
    ) -> Self {
        Self {
            backend_kind,
            entry_contract,
            execution_block_descriptor: GbaMachineArm7tdmiPreparedExecutionBlock::from_static_entry_contract_with_instruction_count(
                entry_contract,
                descriptor_instruction_count,
                exit_kind,
                fallback_condition,
            ),
            execution_guard: GbaMachineArm7tdmiPreparedExecutionGuard::from_static_entry_contract(entry_contract, executable_region_generation),
        }
    }

    pub(crate) const fn backend_kind(self) -> GbaMachineArm7tdmiPreparedExecutionBackendKind {
        self.backend_kind
    }

    pub(super) const fn entry_contract(self) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        self.entry_contract
    }

    #[cfg(test)]
    pub(crate) const fn execution_block_descriptor(self) -> GbaMachineArm7tdmiPreparedExecutionBlock {
        self.execution_block_descriptor
    }

    #[cfg(test)]
    pub(super) fn allows_prepared_execution(
        self,
        machine: &GbaMachine,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Result<bool, DolrusError> {
        self.execution_guard
            .allows_prepared_execution(machine, runtime_window_lease)
    }

    pub(crate) const fn allows_executed_instruction_count(
        self,
        executed_instruction_count: u32,
    ) -> bool {
        self.execution_block_descriptor
            .allows_executed_instruction_count(executed_instruction_count)
    }

    pub(crate) const fn requires_static_fallthrough_exit_validation(
        self,
        executed_instruction_count: u32,
    ) -> bool {
        match self.backend_kind {
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly => self
                .execution_block_descriptor
                .requires_static_fallthrough_exit_validation(executed_instruction_count, self.entry_contract.op_count()),
            GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedExecutionBackendKind {
    RegisterOnly,
    BlockMemory,
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;

    use super::{GbaMachineArm7tdmiPreparedExecutionBackendKind, GbaMachineArm7tdmiPreparedExecutionImageEntry};
    use crate::gba_machine::arm7tdmi_prepared_execution_block::{
        GbaMachineArm7tdmiPreparedExecutionBlockExitKind, GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition,
    };
    use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
    use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;

    #[test]
    fn static_image_entry_groups_descriptor_and_guard_without_allocations() {
        let runtime_window_lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(13);
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0120, ArmExecutionMode::Thumb, 13, 5, 0x0800_012A);

        let image_entry = GbaMachineArm7tdmiPreparedExecutionImageEntry::from_static_entry_contract(
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
            entry_contract,
            runtime_window_lease.executable_region_generation(),
            GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticFallthrough,
            GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::None,
        );

        assert_eq!(image_entry.backend_kind(), GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly);
        let descriptor = image_entry.execution_block_descriptor();
        assert_eq!(descriptor.entry_pc(), 0x0800_0120);
        assert_eq!(descriptor.entry_mode(), ArmExecutionMode::Thumb);
        assert_eq!(descriptor.instruction_count(), 5);
        assert_eq!(descriptor.cycle_envelope().max_cycle_count(), 13);
        assert!(image_entry.allows_executed_instruction_count(5));
        assert!(!image_entry.allows_executed_instruction_count(6));
        assert!(!image_entry.requires_static_fallthrough_exit_validation(4));
        assert!(image_entry.requires_static_fallthrough_exit_validation(5));
        assert_eq!(image_entry.entry_contract(), entry_contract);
    }

    #[test]
    fn static_image_entry_can_allow_terminal_instruction_without_widening_body_contract() {
        let runtime_window_lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(21);
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0200, ArmExecutionMode::Thumb, 21, 3, 0x0800_020A);

        let image_entry = GbaMachineArm7tdmiPreparedExecutionImageEntry::from_static_entry_contract_with_descriptor_instruction_count(
            GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory,
            entry_contract,
            runtime_window_lease.executable_region_generation(),
            4,
            GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticBranch,
            GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::None,
        );

        assert_eq!(image_entry.entry_contract(), entry_contract);
        assert_eq!(image_entry.execution_block_descriptor().instruction_count(), 4);
        assert!(image_entry.allows_executed_instruction_count(4));
        assert!(!image_entry.allows_executed_instruction_count(5));
        assert!(!image_entry.requires_static_fallthrough_exit_validation(3));
        assert!(!image_entry.requires_static_fallthrough_exit_validation(4));
    }

    #[test]
    fn static_image_entry_leaves_block_memory_exit_validation_to_memory_backends() {
        let runtime_window_lease = GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(13);
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0300, ArmExecutionMode::Thumb, 13, 1, 0x0800_0306);

        let image_entry = GbaMachineArm7tdmiPreparedExecutionImageEntry::from_static_entry_contract(
            GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory,
            entry_contract,
            runtime_window_lease.executable_region_generation(),
            GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticFallthrough,
            GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::None,
        );

        assert!(image_entry.allows_executed_instruction_count(1));
        assert!(!image_entry.requires_static_fallthrough_exit_validation(1));
    }
}
