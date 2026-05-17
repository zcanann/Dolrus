use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_arm_core::ArmExecutionMode;

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
#[cfg(test)]
use super::arm7tdmi_effect_block::GbaMachineArm7tdmiExecutionBlock;
use super::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    GbaMachineArm7tdmiPreparedMemoryEntryKind,
};
use super::arm7tdmi_instruction_addressing::{static_instruction_address_for_op, static_instruction_fetch_timing_plan};
use super::arm7tdmi_prepared_execution_block::{GbaMachineArm7tdmiPreparedExecutionBlockExitKind, GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition};
use super::arm7tdmi_prepared_execution_image_entry::{GbaMachineArm7tdmiPreparedExecutionBackendKind, GbaMachineArm7tdmiPreparedExecutionImageEntry};
use super::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use super::arm7tdmi_standard_execution_source::GbaMachineArm7tdmiStandardExecutionSource;
use super::arm7tdmi_timing::GbaMachineArm7tdmiInstructionFetchTimingPlan;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticBlockEntrySource {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    execution_block_handle: ArenaHandle,
}

impl Default for GbaMachineArm7tdmiPreparedStaticBlockEntrySource {
    fn default() -> Self {
        Self {
            instruction_address: 0,
            execution_mode: ArmExecutionMode::Arm,
            execution_block_handle: ArenaHandle::dummy(),
        }
    }
}

impl GbaMachineArm7tdmiPreparedStaticBlockEntrySource {
    pub(super) const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        execution_block_handle: ArenaHandle,
    ) -> Self {
        Self {
            instruction_address,
            execution_mode,
            execution_block_handle,
        }
    }

    pub(super) const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn execution_block_handle(self) -> ArenaHandle {
        self.execution_block_handle
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticEntryContract {
    source: GbaMachineArm7tdmiStandardExecutionSource,
    max_cycle_count: u32,
    op_count: u16,
    static_exit_program_counter: u32,
    entry_source_validation: GbaMachineArm7tdmiPreparedStaticEntrySourceValidation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg(test)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract {
    execution_block_handle: ArenaHandle,
    execution_block: GbaMachineArm7tdmiExecutionBlock,
    execution_image_entry: GbaMachineArm7tdmiPreparedExecutionImageEntry,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract {
    execution_block_handle: ArenaHandle,
    prepared_register_payload_handle: ArenaHandle,
    prepared_direct_memory_payload_handle: ArenaHandle,
    prepared_memory_payload_handle: ArenaHandle,
    prepared_bulk_memory_plan_handle: ArenaHandle,
    memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
    execution_image_entry: GbaMachineArm7tdmiPreparedExecutionImageEntry,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract {
    span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
    span_descriptor: GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor,
    backend_choice: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice {
    #[default]
    Serial,
    DenseMemorySerial,
}

#[cfg(test)]
impl GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract {
    pub(super) const fn new(
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        execution_block: GbaMachineArm7tdmiExecutionBlock,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
        op_count: u16,
        static_exit_program_counter: u32,
    ) -> Self {
        Self::new_with_source_and_descriptor_instruction_count(
            backend_kind,
            prepared_static_source,
            execution_block,
            runtime_window_lease,
            op_count,
            op_count,
            static_exit_program_counter,
        )
    }

    pub(super) const fn new_with_source_and_descriptor_instruction_count(
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        execution_block: GbaMachineArm7tdmiExecutionBlock,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
        op_count: u16,
        descriptor_instruction_count: u16,
        static_exit_program_counter: u32,
    ) -> Self {
        Self::new_with_source_and_descriptor_instruction_count_and_entry_source_validation(
            backend_kind,
            prepared_static_source,
            execution_block,
            runtime_window_lease,
            op_count,
            descriptor_instruction_count,
            static_exit_program_counter,
            GbaMachineArm7tdmiPreparedStaticEntrySourceValidation::CurrentExecution,
        )
    }

    const fn new_with_source_and_descriptor_instruction_count_and_entry_source_validation(
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        execution_block: GbaMachineArm7tdmiExecutionBlock,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
        op_count: u16,
        descriptor_instruction_count: u16,
        static_exit_program_counter: u32,
        entry_source_validation: GbaMachineArm7tdmiPreparedStaticEntrySourceValidation,
    ) -> Self {
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::new(
            prepared_static_source.instruction_address(),
            prepared_static_source.execution_mode(),
            runtime_window_lease.cycle_budget(),
            op_count,
            static_exit_program_counter,
        )
        .with_entry_source_validation(entry_source_validation);
        Self {
            execution_block_handle: prepared_static_source.execution_block_handle(),
            execution_block,
            execution_image_entry: prepared_static_execution_image_entry_for_descriptor(
                backend_kind,
                entry_contract,
                runtime_window_lease,
                descriptor_instruction_count,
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

impl GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract {
    const fn new(
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Self {
        Self {
            execution_block_handle: span_member.execution_block_handle(),
            prepared_register_payload_handle: span_member.prepared_register_payload_handle(),
            prepared_direct_memory_payload_handle: span_member.prepared_direct_memory_payload_handle(),
            prepared_memory_payload_handle: span_member.prepared_memory_payload_handle(),
            prepared_bulk_memory_plan_handle: span_member.prepared_bulk_memory_plan_handle(),
            memory_entry_kind: span_member.memory_entry_kind(),
            execution_image_entry: prepared_static_execution_image_entry_for_descriptor(
                span_member.backend_kind(),
                entry_contract,
                runtime_window_lease,
                span_member.descriptor_instruction_count(),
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

    pub(super) const fn prepared_register_payload_handle(self) -> ArenaHandle {
        self.prepared_register_payload_handle
    }

    pub(super) const fn prepared_direct_memory_payload_handle(self) -> ArenaHandle {
        self.prepared_direct_memory_payload_handle
    }

    pub(super) const fn prepared_memory_payload_handle(self) -> ArenaHandle {
        self.prepared_memory_payload_handle
    }

    pub(super) const fn prepared_bulk_memory_plan_handle(self) -> ArenaHandle {
        self.prepared_bulk_memory_plan_handle
    }

    pub(super) const fn memory_entry_kind(self) -> GbaMachineArm7tdmiPreparedMemoryEntryKind {
        self.memory_entry_kind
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
    pub(super) fn new(
        span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Self {
        let span_descriptor = span.descriptor();
        Self {
            span,
            span_descriptor,
            backend_choice: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::for_descriptor(span_descriptor),
            runtime_window_lease,
        }
    }

    pub(super) const fn span(self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpan {
        self.span
    }

    pub(super) const fn span_descriptor(self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor {
        self.span_descriptor
    }

    pub(super) const fn backend_choice(self) -> GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice {
        self.backend_choice
    }

    pub(super) const fn runtime_window_lease(self) -> GbaMachineArm7tdmiPreparedRuntimeWindowLease {
        self.runtime_window_lease
    }

    pub(super) fn allows_span_entry(
        self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        if !self.has_structural_span_entry() {
            return Ok(false);
        }
        let entry_member = self.span.member_at_offset(0);
        self.entry_contract(entry_member, self.runtime_window_lease.cycle_budget())
            .validate_current_execution(machine)
    }

    pub(super) fn has_structural_span_entry(self) -> bool {
        if !self.runtime_window_lease.has_cycle_budget() {
            return false;
        }
        let entry_member = self.span.member_at_offset(0);
        !entry_member.is_dummy() && entry_member.block_op_offset() == 0
    }

    pub(super) fn entry_contract(
        self,
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        remaining_cycle_budget: u32,
    ) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        GbaMachineArm7tdmiPreparedStaticEntryContract::new(
            span_member.instruction_address(),
            span_member.execution_mode(),
            remaining_cycle_budget,
            span_member.op_count(),
            span_member.static_exit_program_counter(),
        )
        .with_entry_source_validation(Self::entry_source_validation_for_member(span_member))
    }

    #[cfg(test)]
    pub(super) fn block_run_contract(
        self,
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        execution_block: GbaMachineArm7tdmiExecutionBlock,
        remaining_cycle_budget: u32,
    ) -> GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract {
        let runtime_window_lease = self
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        let prepared_static_source = GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new(
            span_member.instruction_address(),
            span_member.execution_mode(),
            span_member.execution_block_handle(),
        );

        GbaMachineArm7tdmiPreparedStaticExecutionBlockRunContract::new_with_source_and_descriptor_instruction_count_and_entry_source_validation(
            span_member.backend_kind(),
            prepared_static_source,
            execution_block,
            runtime_window_lease,
            span_member.op_count(),
            span_member.descriptor_instruction_count(),
            span_member.static_exit_program_counter(),
            Self::entry_source_validation_for_member(span_member),
        )
    }

    pub(super) fn span_member_run_contract(
        self,
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        remaining_cycle_budget: u32,
    ) -> GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract {
        let runtime_window_lease = self
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        let entry_contract = self.entry_contract(span_member, remaining_cycle_budget);
        GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract::new(span_member, entry_contract, runtime_window_lease)
    }

    const fn entry_source_validation_for_member(
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember
    ) -> GbaMachineArm7tdmiPreparedStaticEntrySourceValidation {
        if span_member.block_op_offset() == 0 {
            GbaMachineArm7tdmiPreparedStaticEntrySourceValidation::CurrentExecution
        } else {
            GbaMachineArm7tdmiPreparedStaticEntrySourceValidation::TrustedSpanFallthrough
        }
    }
}

const fn prepared_static_execution_image_entry_for_descriptor(
    backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    descriptor_instruction_count: u16,
) -> GbaMachineArm7tdmiPreparedExecutionImageEntry {
    let descriptor_exit_kind = if descriptor_instruction_count > entry_contract.op_count() {
        GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticBranch
    } else {
        GbaMachineArm7tdmiPreparedExecutionBlockExitKind::StaticFallthrough
    };
    entry_contract.prepared_execution_image_entry_with_descriptor_instruction_count(
        backend_kind,
        runtime_window_lease.executable_region_generation(),
        descriptor_instruction_count,
        descriptor_exit_kind,
        GbaMachineArm7tdmiPreparedExecutionBlockFallbackCondition::None,
    )
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice {
    const fn for_descriptor(span_descriptor: GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor) -> Self {
        if span_descriptor.is_uniform_dense_memory_candidate() {
            Self::DenseMemorySerial
        } else {
            Self::Serial
        }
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

    #[cfg(test)]
    pub(super) const fn new_from_source(
        prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        max_cycle_count: u32,
        op_count: u16,
        static_exit_program_counter: u32,
    ) -> Self {
        Self::new(
            prepared_static_source.instruction_address(),
            prepared_static_source.execution_mode(),
            max_cycle_count,
            op_count,
            static_exit_program_counter,
        )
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

    pub(super) const fn with_op_count_and_static_exit_program_counter(
        self,
        op_count: u16,
        static_exit_program_counter: u32,
    ) -> Self {
        Self {
            source: self.source,
            max_cycle_count: self.max_cycle_count,
            op_count,
            static_exit_program_counter,
            entry_source_validation: self.entry_source_validation,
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
    use emulation_common_effect_graph_representations::EffectGraphMemoryEffectLayout;

    use super::*;
    use crate::gba_machine::arm7tdmi_effect_block::{
        GbaMachineArm7tdmiExecutableEffectBlockTable, GbaMachineArm7tdmiExecutionBlock, GbaMachineArm7tdmiPreparedExecutionBlockSpan,
        GbaMachineArm7tdmiPreparedMemoryEntryKind,
    };
    use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;

    #[test]
    fn span_member_contracts_trust_only_fallthrough_members_after_the_entry_block() {
        let span_run_contract = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::new(
            GbaMachineArm7tdmiPreparedExecutionBlockSpan::new(ArenaHandle::new(1, 4), 2),
            GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(16),
        );
        let span = span_run_contract.span();

        assert_eq!(
            span_run_contract.backend_choice(),
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::Serial
        );

        let entry_member_contract = span_run_contract
            .block_run_contract(span.member_at_offset(0), GbaMachineArm7tdmiExecutionBlock::default(), 16)
            .entry_contract();
        let fallthrough_member_contract = span_run_contract
            .block_run_contract(span.member_at_offset(1), GbaMachineArm7tdmiExecutionBlock::default(), 14)
            .entry_contract();

        assert!(entry_member_contract.requires_current_execution_source_validation());
        assert!(!fallthrough_member_contract.requires_current_execution_source_validation());
    }

    #[test]
    fn dense_memory_span_contracts_choose_dense_memory_serial_backend() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_0008,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            2,
            EffectGraphMemoryEffectLayout::copy(0, 1, 2, 4, 2, 0, 16),
        );
        table.record_static_prepared_memory_entry_with_layout(
            0x0800_000C,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DenseMemory,
            3,
            EffectGraphMemoryEffectLayout::copy(0, 1, 2, 4, 3, 8, 24),
        );

        let first_handle = table.static_run_handle(0x0800_0008, ArmExecutionMode::Thumb);
        let span = table.static_prepared_execution_block_span_from_handle(0x0800_0008, ArmExecutionMode::Thumb, first_handle, 8);
        let span_run_contract =
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::new(span, GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(32));

        assert_eq!(
            span_run_contract.backend_choice(),
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::DenseMemorySerial
        );
    }
}
