use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_arm_core::ArmExecutionMode;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_effect_block::{GbaMachineArm7tdmiExecutionBlock, GbaMachineArm7tdmiPreparedExecutionBlockSpan};
use super::arm7tdmi_instruction_addressing::{static_instruction_address_for_op, static_instruction_fetch_timing_plan};
use super::arm7tdmi_prepared_execution_block::{GbaMachineArm7tdmiPreparedExecutionBlockExitKind, GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition};
use super::arm7tdmi_prepared_execution_image_entry::{GbaMachineArm7tdmiPreparedExecutionBackendKind, GbaMachineArm7tdmiPreparedExecutionImageEntry};
use super::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use super::arm7tdmi_standard_execution_source::GbaMachineArm7tdmiStandardExecutionSource;
use super::arm7tdmi_timing::GbaMachineArm7tdmiInstructionFetchTimingPlan;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticEntryContract {
    source: GbaMachineArm7tdmiStandardExecutionSource,
    max_cycle_count: u32,
    op_count: u16,
    static_exit_program_counter: u32,
    entry_source_validation: GbaMachineArm7tdmiPreparedStaticEntrySourceValidation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract {
    execution_block_handle: ArenaHandle,
    execution_block: GbaMachineArm7tdmiExecutionBlock,
    execution_image_entry: GbaMachineArm7tdmiPreparedExecutionImageEntry,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract {
    span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
    entry_instruction_address: u32,
    execution_mode: ArmExecutionMode,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    entry_static_exit_program_counter: u32,
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract {
    #[cfg(test)]
    pub(super) const fn new(
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        execution_block_handle: ArenaHandle,
        execution_block: GbaMachineArm7tdmiExecutionBlock,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
        op_count: u16,
        static_exit_program_counter: u32,
    ) -> Self {
        Self::new_with_descriptor_instruction_count(
            backend_kind,
            execution_block_handle,
            execution_block,
            instruction_address,
            execution_mode,
            runtime_window_lease,
            op_count,
            op_count,
            static_exit_program_counter,
        )
    }

    pub(super) const fn new_with_descriptor_instruction_count(
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        execution_block_handle: ArenaHandle,
        execution_block: GbaMachineArm7tdmiExecutionBlock,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
        op_count: u16,
        descriptor_instruction_count: u16,
        static_exit_program_counter: u32,
    ) -> Self {
        Self::new_with_descriptor_instruction_count_and_entry_source_validation(
            backend_kind,
            execution_block_handle,
            execution_block,
            instruction_address,
            execution_mode,
            runtime_window_lease,
            op_count,
            descriptor_instruction_count,
            static_exit_program_counter,
            GbaMachineArm7tdmiPreparedStaticEntrySourceValidation::CurrentExecution,
        )
    }

    pub(super) const fn new_with_descriptor_instruction_count_and_trusted_span_fallthrough_entry_source(
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        execution_block_handle: ArenaHandle,
        execution_block: GbaMachineArm7tdmiExecutionBlock,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
        op_count: u16,
        descriptor_instruction_count: u16,
        static_exit_program_counter: u32,
    ) -> Self {
        Self::new_with_descriptor_instruction_count_and_entry_source_validation(
            backend_kind,
            execution_block_handle,
            execution_block,
            instruction_address,
            execution_mode,
            runtime_window_lease,
            op_count,
            descriptor_instruction_count,
            static_exit_program_counter,
            GbaMachineArm7tdmiPreparedStaticEntrySourceValidation::TrustedSpanFallthrough,
        )
    }

    const fn new_with_descriptor_instruction_count_and_entry_source_validation(
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        execution_block_handle: ArenaHandle,
        execution_block: GbaMachineArm7tdmiExecutionBlock,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
        op_count: u16,
        descriptor_instruction_count: u16,
        static_exit_program_counter: u32,
        entry_source_validation: GbaMachineArm7tdmiPreparedStaticEntrySourceValidation,
    ) -> Self {
        let descriptor_exit_kind = if descriptor_instruction_count > op_count {
            GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticBranch
        } else {
            GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticFallthrough
        };
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(
            instruction_address,
            execution_mode,
            runtime_window_lease.cycle_budget(),
            op_count,
            static_exit_program_counter,
        )
        .with_entry_source_validation(entry_source_validation);
        Self {
            execution_block_handle,
            execution_block,
            execution_image_entry: entry_contract.prepared_execution_image_entry_with_descriptor_instruction_count(
                backend_kind,
                runtime_window_lease.executable_region_generation(),
                descriptor_instruction_count,
                descriptor_exit_kind,
                GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::None,
            ),
            runtime_window_lease,
        }
    }

    pub(super) const fn backend_kind(self) -> GbaMachineArm7tdmiPreparedExecutionBackendKind {
        self.execution_image_entry.backend_kind()
    }

    pub(super) const fn execution_block_handle(self) -> ArenaHandle {
        self.execution_block_handle
    }

    pub(super) const fn execution_block(self) -> GbaMachineArm7tdmiExecutionBlock {
        self.execution_block
    }

    pub(super) const fn entry_contract(self) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        self.execution_image_entry.entry_contract()
    }

    pub(super) const fn execution_image_entry(self) -> GbaMachineArm7tdmiPreparedExecutionImageEntry {
        self.execution_image_entry
    }

    pub(super) const fn runtime_window_lease(self) -> GbaMachineArm7tdmiPreparedRuntimeWindowLease {
        self.runtime_window_lease
    }
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract {
    pub(super) const fn new(
        span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
        entry_instruction_address: u32,
        execution_mode: ArmExecutionMode,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
        entry_static_exit_program_counter: u32,
    ) -> Self {
        Self {
            span,
            entry_instruction_address,
            execution_mode,
            runtime_window_lease,
            entry_static_exit_program_counter,
        }
    }

    pub(super) const fn span(self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
        self.span
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn runtime_window_lease(self) -> GbaMachineArm7tdmiPreparedRuntimeWindowLease {
        self.runtime_window_lease
    }

    pub(super) fn instruction_address_for_block_offset(
        self,
        block_offset: u16,
    ) -> Result<u32, DolrusError> {
        static_instruction_address_for_op(self.entry_instruction_address, self.execution_mode, u32::from(block_offset))
    }

    pub(super) fn static_exit_program_counter_for_block_offset(
        self,
        block_offset: u16,
        op_count: u16,
    ) -> Result<u32, DolrusError> {
        if block_offset == 0 {
            return Ok(self.entry_static_exit_program_counter);
        }

        static_instruction_address_for_op(
            self.instruction_address_for_block_offset(block_offset)?,
            self.execution_mode,
            u32::from(op_count).saturating_add(2),
        )
    }

    pub(super) fn block_run_contract(
        self,
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        execution_block_handle: ArenaHandle,
        execution_block: GbaMachineArm7tdmiExecutionBlock,
        block_offset: u16,
        op_count: u16,
        descriptor_instruction_count: u16,
        remaining_cycle_budget: u32,
    ) -> Result<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract, DolrusError> {
        let instruction_address = self.instruction_address_for_block_offset(block_offset)?;
        let runtime_window_lease = self
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        let static_exit_program_counter = self.static_exit_program_counter_for_block_offset(block_offset, op_count)?;
        if block_offset == 0 {
            return Ok(
                GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract::new_with_descriptor_instruction_count(
                    backend_kind,
                    execution_block_handle,
                    execution_block,
                    instruction_address,
                    self.execution_mode,
                    runtime_window_lease,
                    op_count,
                    descriptor_instruction_count,
                    static_exit_program_counter,
                ),
            );
        }

        Ok(
            GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract::new_with_descriptor_instruction_count_and_trusted_span_fallthrough_entry_source(
                backend_kind,
                execution_block_handle,
                execution_block,
                instruction_address,
                self.execution_mode,
                runtime_window_lease,
                op_count,
                descriptor_instruction_count,
                static_exit_program_counter,
            ),
        )
    }
}

impl GbaMachineArm7tdmiPreparedStaticEntryContract {
    pub(super) const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        op_count: u16,
        static_exit_program_counter: u32,
    ) -> Self {
        Self {
            source: GbaMachineArm7tdmiStandardExecutionSource::new(instruction_address, execution_mode),
            max_cycle_count,
            op_count,
            static_exit_program_counter,
            entry_source_validation: GbaMachineArm7tdmiPreparedStaticEntrySourceValidation::CurrentExecution,
        }
    }

    const fn with_entry_source_validation(
        self,
        entry_source_validation: GbaMachineArm7tdmiPreparedStaticEntrySourceValidation,
    ) -> Self {
        Self {
            source: self.source,
            max_cycle_count: self.max_cycle_count,
            op_count: self.op_count,
            static_exit_program_counter: self.static_exit_program_counter,
            entry_source_validation,
        }
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.source.instruction_address()
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.source.execution_mode()
    }

    pub(super) const fn max_cycle_count(self) -> u32 {
        self.max_cycle_count
    }

    pub(super) const fn op_count(self) -> u16 {
        self.op_count
    }

    pub(super) const fn static_exit_program_counter(self) -> u32 {
        self.static_exit_program_counter
    }

    pub(super) const fn requires_current_execution_source_validation(self) -> bool {
        self.entry_source_validation
            .requires_current_execution_source_validation()
    }

    #[cfg(test)]
    pub(super) const fn prepared_execution_block_descriptor(
        self,
        exit_kind: GbaMachineArm7tdmiPreparedExecutionBlockExitKind,
        fallback_condition: GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition,
    ) -> super::arm7tdmi_prepared_execution_block::GbaMachineArm7tdmiPreparedExecutionBlock {
        super::arm7tdmi_prepared_execution_block::GbaMachineArm7tdmiPreparedExecutionBlock::from_static_entry_contract(self, exit_kind, fallback_condition)
    }

    pub(super) const fn prepared_execution_image_entry_with_descriptor_instruction_count(
        self,
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        executable_region_generation: u32,
        descriptor_instruction_count: u16,
        exit_kind: GbaMachineArm7tdmiPreparedExecutionBlockExitKind,
        fallback_condition: GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition,
    ) -> GbaMachineArm7tdmiPreparedExecutionImageEntry {
        GbaMachineArm7tdmiPreparedExecutionImageEntry::from_static_entry_contract_with_descriptor_instruction_count(
            backend_kind,
            self,
            executable_region_generation,
            descriptor_instruction_count,
            exit_kind,
            fallback_condition,
        )
    }

    pub(super) fn validate_current_execution(
        self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        if !self.requires_current_execution_source_validation() {
            return Ok(true);
        }

        Ok(machine.standard_arm7tdmi_execution_source_for_current_execution()? == self.source)
    }

    pub(super) fn source_for_op_index(
        self,
        op_index: u16,
    ) -> Result<GbaMachineArm7tdmiStandardExecutionSource, DolrusError> {
        Ok(GbaMachineArm7tdmiStandardExecutionSource::new(
            self.instruction_address_for_op_index(op_index)?,
            self.execution_mode(),
        ))
    }

    pub(super) fn instruction_address_for_op_index(
        self,
        op_index: u16,
    ) -> Result<u32, DolrusError> {
        static_instruction_address_for_op(self.instruction_address(), self.execution_mode(), u32::from(op_index))
    }

    pub(super) fn instruction_fetch_timing_plan_for_op_index(
        self,
        op_index: u16,
    ) -> Result<GbaMachineArm7tdmiInstructionFetchTimingPlan, DolrusError> {
        Ok(static_instruction_fetch_timing_plan(
            self.instruction_address_for_op_index(op_index)?,
            self.execution_mode(),
        ))
    }

    pub(super) fn validate_static_exit(
        self,
        machine: &GbaMachine,
        context: &str,
    ) -> Result<(), DolrusError> {
        let actual_exit_address = machine
            .arm7tdmi_register_file
            .read_register(emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
        if actual_exit_address != self.static_exit_program_counter {
            return Err(DolrusError::new(format!(
                "gba machine {context} exited at {actual_exit_address:08X} instead of static exit {expected_exit_address:08X}",
                expected_exit_address = self.static_exit_program_counter
            )));
        }
        Ok(())
    }

    pub(super) const fn run_step(
        self,
        total_cycle_count: u32,
        executed_instruction_count: u32,
    ) -> GbaMachineArm7tdmiActiveBlockTailRunStep {
        GbaMachineArm7tdmiActiveBlockTailRunStep::new(total_cycle_count, executed_instruction_count, None)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticEntrySourceValidation {
    #[default]
    CurrentExecution,
    TrustedSpanFallthrough,
}

impl GbaMachineArm7tdmiPreparedStaticEntrySourceValidation {
    const fn requires_current_execution_source_validation(self) -> bool {
        matches!(self, Self::CurrentExecution)
    }
}

#[cfg(test)]
mod tests {
    use common_types::ArenaHandle;
    use emulation_arm_core::ArmExecutionMode;

    use super::*;
    use crate::gba_machine::arm7tdmi_effect_block::{GbaMachineArm7tdmiExecutionBlock, GbaMachineArm7tdmiPreparedExecutionBlockSpan};
    use crate::gba_machine::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind;
    use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;

    #[test]
    fn span_member_contracts_trust_only_fallthrough_members_after_the_entry_block() {
        let span_run_contract = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::new(
            GbaMachineArm7tdmiPreparedExecutionBlockSpan::new(ArenaHandle::new(1, 4), 2),
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(16),
            0x0800_0006,
        );

        let entry_member_contract = span_run_contract
            .block_run_contract(
                GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
                ArenaHandle::new(1, 4),
                GbaMachineArm7tdmiExecutionBlock::default(),
                0,
                1,
                1,
                16,
            )
            .unwrap();
        let fallthrough_member_contract = span_run_contract
            .block_run_contract(
                GbaMachineArm7tdmiPreparedExecutionBackendKind::RegisterOnly,
                ArenaHandle::new(1, 5),
                GbaMachineArm7tdmiExecutionBlock::default(),
                1,
                1,
                1,
                14,
            )
            .unwrap();

        assert!(
            entry_member_contract
                .entry_contract()
                .requires_current_execution_source_validation()
        );
        assert!(
            !fallthrough_member_contract
                .entry_contract()
                .requires_current_execution_source_validation()
        );
    }
}
