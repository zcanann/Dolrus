#[cfg(any(test, debug_assertions))]
use super::arm7tdmi_prepared_execution_exit::GbaMachineArm7tdmiPreparedExecutionExitKind;
#[cfg(any(test, debug_assertions))]
use super::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;

#[cfg(any(test, debug_assertions))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiPreparedExecutionImageEntry {
    backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    descriptor_instruction_count: u16,
    exit_kind: GbaMachineArm7tdmiPreparedExecutionExitKind,
}

#[cfg(any(test, debug_assertions))]
impl GbaMachineArm7tdmiPreparedExecutionImageEntry {
    pub(super) const fn from_static_entry_contract_with_descriptor_instruction_count(
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        descriptor_instruction_count: u16,
        exit_kind: GbaMachineArm7tdmiPreparedExecutionExitKind,
    ) -> Self {
        let descriptor_instruction_count = if descriptor_instruction_count < entry_contract.op_count() {
            entry_contract.op_count()
        } else {
            descriptor_instruction_count
        };
        Self {
            backend_kind,
            entry_contract,
            descriptor_instruction_count,
            exit_kind,
        }
    }

    #[cfg(test)]
    const fn backend_kind(&self) -> GbaMachineArm7tdmiPreparedExecutionBackendKind {
        self.backend_kind
    }

    #[cfg(test)]
    const fn entry_contract(&self) -> &GbaMachineArm7tdmiPreparedStaticEntryContract {
        &self.entry_contract
    }

    pub(crate) const fn allows_executed_instruction_count(
        &self,
        executed_instruction_count: u32,
    ) -> bool {
        match self.backend_kind {
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly => {
                executed_instruction_count != 0
                    && (executed_instruction_count <= self.descriptor_instruction_count as u32
                        || !matches!(self.exit_kind, GbaMachineArm7tdmiPreparedExecutionExitKind::StaticFallthrough))
            }
            GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory => executed_instruction_count != 0,
            GbaMachineArm7tdmiPreparedExecutionBackendKind::Control => executed_instruction_count == self.descriptor_instruction_count as u32,
        }
    }

    pub(crate) const fn requires_static_fallthrough_exit_validation(
        &self,
        executed_instruction_count: u32,
    ) -> bool {
        match self.backend_kind {
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly => match self.exit_kind {
                GbaMachineArm7tdmiPreparedExecutionExitKind::StaticFallthrough => executed_instruction_count == self.entry_contract.op_count() as u32,
                _ => false,
            },
            GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory => false,
            GbaMachineArm7tdmiPreparedExecutionBackendKind::Control => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPreparedExecutionBackendKind {
    RegisterOnly,
    BlockMemory,
    Control,
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;

    use super::{GbaMachineArm7tdmiPreparedExecutionBackendKind, GbaMachineArm7tdmiPreparedExecutionImageEntry};
    use crate::gba_machine::arm7tdmi_prepared_execution_exit::GbaMachineArm7tdmiPreparedExecutionExitKind;
    use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::GbaMachineArm7tdmiPreparedStaticEntryContract;

    #[test]
    fn static_image_entry_groups_backend_contract_and_exit_validation_without_allocations() {
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0120, ArmExecutionMode::Thumb, 13, 5, 0x0800_012A);

        let image_entry = GbaMachineArm7tdmiPreparedExecutionImageEntry::from_static_entry_contract_with_descriptor_instruction_count(
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
            entry_contract,
            entry_contract.op_count(),
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticFallthrough,
        );

        assert_eq!(image_entry.backend_kind(), GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly);
        assert_eq!(image_entry.entry_contract(), &entry_contract);
        assert!(image_entry.allows_executed_instruction_count(5));
        assert!(!image_entry.allows_executed_instruction_count(6));
        assert!(!image_entry.requires_static_fallthrough_exit_validation(4));
        assert!(image_entry.requires_static_fallthrough_exit_validation(5));
    }

    #[test]
    fn static_image_entry_can_allow_terminal_instruction_without_widening_body_contract() {
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0200, ArmExecutionMode::Thumb, 21, 3, 0x0800_020A);

        let image_entry = GbaMachineArm7tdmiPreparedExecutionImageEntry::from_static_entry_contract_with_descriptor_instruction_count(
            GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory,
            entry_contract,
            4,
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticBranch,
        );

        assert_eq!(image_entry.entry_contract(), &entry_contract);
        assert!(image_entry.allows_executed_instruction_count(4));
        assert!(image_entry.allows_executed_instruction_count(5));
        assert!(!image_entry.requires_static_fallthrough_exit_validation(3));
        assert!(!image_entry.requires_static_fallthrough_exit_validation(4));
    }

    #[test]
    fn static_image_entry_allows_register_dynamic_exit_repetition() {
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0500, ArmExecutionMode::Thumb, 64, 2, 0x0800_0508);

        let image_entry = GbaMachineArm7tdmiPreparedExecutionImageEntry::from_static_entry_contract_with_descriptor_instruction_count(
            GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
            entry_contract,
            3,
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticBranch,
        );

        assert!(image_entry.allows_executed_instruction_count(3));
        assert!(image_entry.allows_executed_instruction_count(6));
        assert!(!image_entry.allows_executed_instruction_count(0));
    }

    #[test]
    fn static_image_entry_leaves_block_memory_exit_validation_to_memory_backends() {
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0300, ArmExecutionMode::Thumb, 13, 1, 0x0800_0306);

        let image_entry = GbaMachineArm7tdmiPreparedExecutionImageEntry::from_static_entry_contract_with_descriptor_instruction_count(
            GbaMachineArm7tdmiPreparedExecutionBackendKind::BlockMemory,
            entry_contract,
            entry_contract.op_count(),
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticFallthrough,
        );

        assert!(image_entry.allows_executed_instruction_count(1));
        assert!(image_entry.allows_executed_instruction_count(3));
        assert!(!image_entry.allows_executed_instruction_count(0));
        assert!(!image_entry.requires_static_fallthrough_exit_validation(1));
    }

    #[test]
    fn static_image_entry_requires_control_runs_to_retire_the_descriptor() {
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(0x0800_0400, ArmExecutionMode::Thumb, 13, 1, 0x0800_0406);

        let image_entry = GbaMachineArm7tdmiPreparedExecutionImageEntry::from_static_entry_contract_with_descriptor_instruction_count(
            GbaMachineArm7tdmiPreparedExecutionBackendKind::Control,
            entry_contract,
            1,
            GbaMachineArm7tdmiPreparedExecutionExitKind::StaticBranch,
        );

        assert!(image_entry.allows_executed_instruction_count(1));
        assert!(!image_entry.allows_executed_instruction_count(0));
        assert!(!image_entry.allows_executed_instruction_count(2));
        assert!(!image_entry.requires_static_fallthrough_exit_validation(1));
    }
}
