use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract};

use super::GbaMachine;
use super::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use super::arm7tdmi_effect_block::{
    GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT, GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute,
    GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute, GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor,
    GbaMachineArm7tdmiPreparedExecutionBlockSpanHead, GbaMachineArm7tdmiPreparedExecutionBlockSpanMember, GbaMachineArm7tdmiPreparedMemoryEntryKind,
    GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute,
};
use super::arm7tdmi_instruction_addressing::{instruction_address_for_execution, static_instruction_address_for_op, static_instruction_fetch_timing_plan};
#[cfg(any(test, debug_assertions))]
use super::arm7tdmi_prepared_execution_exit::GbaMachineArm7tdmiPreparedExecutionExitKind;
#[cfg(any(test, debug_assertions))]
use super::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionBackendKind;
#[cfg(any(test, debug_assertions))]
use super::arm7tdmi_prepared_execution_image_entry::GbaMachineArm7tdmiPreparedExecutionImageEntry;
use super::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use super::arm7tdmi_prepared_static_execution_block_trusted_exit::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit, trusted_static_exit_for_execution_block_member,
};
use super::arm7tdmi_standard_execution_source::GbaMachineArm7tdmiStandardExecutionSource;
use super::arm7tdmi_timing::GbaMachineArm7tdmiInstructionFetchTimingPlan;
use crate::gba_machine_arm7tdmi_performance_counters::GbaMachineArm7tdmiPreparedEffectBlockEntryClass;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticBlockEntrySource {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    execution_block_handle: ArenaHandle,
    prepared_span_execution_payload_handle: ArenaHandle,
    op_count: u16,
    span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
}

impl Default for GbaMachineArm7tdmiPreparedStaticBlockEntrySource {
    fn default() -> Self {
        Self {
            instruction_address: 0,
            execution_mode: ArmExecutionMode::Arm,
            execution_block_handle: ArenaHandle::dummy(),
            prepared_span_execution_payload_handle: ArenaHandle::dummy(),
            op_count: 0,
            span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::default(),
        }
    }
}

impl GbaMachineArm7tdmiPreparedStaticBlockEntrySource {
    pub(super) const fn new_with_span_head(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        execution_block_handle: ArenaHandle,
        prepared_span_execution_payload_handle: ArenaHandle,
        span_head: GbaMachineArm7tdmiPreparedExecutionBlockSpanHead,
    ) -> Self {
        Self {
            instruction_address,
            execution_mode,
            execution_block_handle,
            prepared_span_execution_payload_handle,
            op_count: span_head.member().op_count(),
            span_head,
        }
    }

    pub(super) const fn new_with_entry_member_and_successor_member(
        entry_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        successor_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    ) -> Self {
        Self::new_with_span_head(
            entry_member.instruction_address(),
            entry_member.execution_mode(),
            entry_member.execution_block_handle(),
            ArenaHandle::dummy(),
            GbaMachineArm7tdmiPreparedExecutionBlockSpanHead::new(entry_member, successor_member),
        )
    }

    pub(super) const fn is_dummy(&self) -> bool {
        self.op_count == 0
    }

    pub(super) const fn instruction_address(&self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn execution_mode(&self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn execution_block_handle(&self) -> ArenaHandle {
        self.execution_block_handle
    }

    pub(super) const fn prepared_span_execution_payload_handle(&self) -> ArenaHandle {
        self.prepared_span_execution_payload_handle
    }

    pub(super) const fn op_count(&self) -> u16 {
        self.op_count
    }

    pub(super) const fn span_head(&self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanHead {
        self.span_head
    }

    pub(super) const fn entry_member(&self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
        self.span_head.member()
    }

    pub(super) const fn can_extend_span(&self) -> bool {
        self.span_head.can_extend_span()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticEntryContract {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    max_cycle_count: u32,
    op_count: u16,
    static_exit_program_counter: u32,
    entry_source_validation: GbaMachineArm7tdmiPreparedStaticEntrySourceValidation,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract {
    prepared_register_payload_handle: ArenaHandle,
    prepared_direct_memory_payload_handle: ArenaHandle,
    prepared_bulk_memory_plan_handle: ArenaHandle,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    foreground_entry_route: GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute,
    entry_class: GbaMachineArm7tdmiPreparedEffectBlockEntryClass,
    memory_entry_kind: GbaMachineArm7tdmiPreparedMemoryEntryKind,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    block_memory_backend_route: GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute,
    direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
    exit_contract: EffectGraphPreparedExitContract,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    #[cfg(any(test, debug_assertions))]
    execution_image_entry: GbaMachineArm7tdmiPreparedExecutionImageEntry,
    #[cfg(any(test, debug_assertions))]
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract {
    payload_handle: ArenaHandle,
    #[cfg(test)]
    inline_payload: Option<Box<GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload>>,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload {
    span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
    backend_choice: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice,
    execution_route: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanExecutionRoute,
    successor_source_after_span_completion: Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource>,
    member_payloads: [GbaMachineArm7tdmiPreparedStaticSpanMemberPayload; GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT],
    register_only: bool,
    register_or_control_noop_without_dynamic_control_exit: bool,
    register_or_control_noop_op_count: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticSpanMemberPayload {
    span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    successor_source_after_member: Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource>,
}

impl Default for GbaMachineArm7tdmiPreparedStaticSpanMemberPayload {
    fn default() -> Self {
        Self::DUMMY
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice {
    #[default]
    Serial,
    DenseMemorySerial,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanExecutionRoute {
    #[default]
    Serial,
    DenseMemorySerial,
}

impl GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract {
    #[cfg(test)]
    pub(super) const fn new(
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Self {
        #[cfg(any(test, debug_assertions))]
        let backend_kind = span_member.backend_kind();
        #[cfg(not(any(test, debug_assertions)))]
        let _ = runtime_window_lease;
        Self {
            prepared_register_payload_handle: span_member.prepared_register_payload_handle(),
            prepared_direct_memory_payload_handle: span_member.prepared_direct_memory_payload_handle(),
            prepared_bulk_memory_plan_handle: span_member.prepared_bulk_memory_plan_handle(),
            entry_contract,
            foreground_entry_route: span_member.foreground_entry_route(),
            entry_class: span_member.entry_class(),
            memory_entry_kind: span_member.memory_entry_kind(),
            memory_effect_layout: span_member.memory_effect_layout(),
            block_memory_backend_route: span_member.block_memory_backend_route(),
            direct_memory_payload_route: span_member.direct_memory_payload_route(),
            exit_contract: span_member.exit_contract(),
            trusted_static_exit: trusted_static_exit_for_execution_block_member(span_member),
            #[cfg(any(test, debug_assertions))]
            execution_image_entry: entry_contract.prepared_execution_image_entry_with_descriptor_instruction_count(
                backend_kind,
                span_member.descriptor_instruction_count(),
                span_member.prepared_execution_exit_kind(),
            ),
            #[cfg(any(test, debug_assertions))]
            runtime_window_lease,
        }
    }

    pub(super) const fn new_with_trusted_static_exit(
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
        trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    ) -> Self {
        #[cfg(any(test, debug_assertions))]
        let backend_kind = span_member.backend_kind();
        #[cfg(not(any(test, debug_assertions)))]
        let _ = runtime_window_lease;
        Self {
            prepared_register_payload_handle: span_member.prepared_register_payload_handle(),
            prepared_direct_memory_payload_handle: span_member.prepared_direct_memory_payload_handle(),
            prepared_bulk_memory_plan_handle: span_member.prepared_bulk_memory_plan_handle(),
            entry_contract,
            foreground_entry_route: span_member.foreground_entry_route(),
            entry_class: span_member.entry_class(),
            memory_entry_kind: span_member.memory_entry_kind(),
            memory_effect_layout: span_member.memory_effect_layout(),
            block_memory_backend_route: span_member.block_memory_backend_route(),
            direct_memory_payload_route: span_member.direct_memory_payload_route(),
            exit_contract: span_member.exit_contract(),
            trusted_static_exit,
            #[cfg(any(test, debug_assertions))]
            execution_image_entry: entry_contract.prepared_execution_image_entry_with_descriptor_instruction_count(
                backend_kind,
                span_member.descriptor_instruction_count(),
                span_member.prepared_execution_exit_kind(),
            ),
            #[cfg(any(test, debug_assertions))]
            runtime_window_lease,
        }
    }

    pub(super) const fn foreground_entry_route(&self) -> GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute {
        self.foreground_entry_route
    }

    pub(super) const fn entry_class(&self) -> GbaMachineArm7tdmiPreparedEffectBlockEntryClass {
        self.entry_class
    }

    pub(super) const fn prepared_register_payload_handle(&self) -> ArenaHandle {
        self.prepared_register_payload_handle
    }

    pub(super) const fn prepared_direct_memory_payload_handle(&self) -> ArenaHandle {
        self.prepared_direct_memory_payload_handle
    }

    pub(super) const fn prepared_bulk_memory_plan_handle(&self) -> ArenaHandle {
        self.prepared_bulk_memory_plan_handle
    }

    pub(super) const fn memory_entry_kind(&self) -> GbaMachineArm7tdmiPreparedMemoryEntryKind {
        self.memory_entry_kind
    }

    pub(super) const fn memory_effect_layout(&self) -> EffectGraphMemoryEffectLayout {
        self.memory_effect_layout
    }

    pub(super) const fn block_memory_backend_route(&self) -> GbaMachineArm7tdmiPreparedBlockMemoryBackendRoute {
        self.block_memory_backend_route
    }

    pub(super) const fn direct_memory_payload_route(&self) -> GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute {
        self.direct_memory_payload_route
    }

    pub(super) const fn exit_contract(&self) -> EffectGraphPreparedExitContract {
        self.exit_contract
    }

    pub(super) const fn trusted_static_exit(&self) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit> {
        self.trusted_static_exit
    }

    pub(super) const fn entry_contract(&self) -> &GbaMachineArm7tdmiPreparedStaticEntryContract {
        &self.entry_contract
    }

    #[cfg(any(test, debug_assertions))]
    pub(super) const fn execution_image_entry(&self) -> &GbaMachineArm7tdmiPreparedExecutionImageEntry {
        &self.execution_image_entry
    }

    #[cfg(any(test, debug_assertions))]
    pub(super) const fn runtime_window_lease(&self) -> &GbaMachineArm7tdmiPreparedRuntimeWindowLease {
        &self.runtime_window_lease
    }
}

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract {
    #[cfg(test)]
    pub(super) fn new(
        span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Self {
        let payload = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload::new(span, None);
        Self::from_inline_payload(payload, runtime_window_lease)
    }

    #[cfg(test)]
    pub(in crate::gba_machine) fn from_inline_payload(
        payload: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Self {
        Self {
            payload_handle: ArenaHandle::dummy(),
            inline_payload: Some(Box::new(payload)),
            runtime_window_lease,
        }
    }

    pub(in crate::gba_machine) const fn from_payload_handle(
        payload_handle: ArenaHandle,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Self {
        Self {
            payload_handle,
            #[cfg(test)]
            inline_payload: None,
            runtime_window_lease,
        }
    }

    fn payload<'payload>(
        &'payload self,
        machine: &'payload GbaMachine,
    ) -> &'payload GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload {
        #[cfg(test)]
        if let Some(payload) = self.inline_payload.as_deref() {
            return payload;
        }
        machine.prepared_static_span_execution_block_payload_ref_for_handle(self.payload_handle)
    }

    #[cfg(test)]
    pub(super) fn span<'payload>(
        &'payload self,
        machine: &'payload GbaMachine,
    ) -> &'payload GbaMachineArm7tdmiPreparedExecutionBlockSpan {
        &self.payload(machine).span
    }

    pub(super) fn span_descriptor(
        &self,
        machine: &GbaMachine,
    ) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanDescriptor {
        self.payload(machine).span.descriptor()
    }

    #[cfg(test)]
    pub(super) fn backend_choice(
        &self,
        machine: &GbaMachine,
    ) -> GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice {
        self.payload(machine).backend_choice
    }

    pub(super) fn execution_route(
        &self,
        machine: &GbaMachine,
    ) -> GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanExecutionRoute {
        self.payload(machine).execution_route
    }

    pub(super) const fn runtime_window_lease(&self) -> &GbaMachineArm7tdmiPreparedRuntimeWindowLease {
        &self.runtime_window_lease
    }

    pub(super) fn is_runnable(
        &self,
        machine: &GbaMachine,
    ) -> bool {
        let payload = self.payload(machine);
        !payload.is_dummy() && !payload.span.descriptor().is_empty() && self.has_structural_span_entry(machine)
    }

    pub(super) fn successor_source_after_span_completion(
        &self,
        machine: &GbaMachine,
    ) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
        self.payload(machine).successor_source_after_span_completion
    }

    pub(super) fn member_payload_at_offset(
        &self,
        machine: &GbaMachine,
        member_offset: u16,
    ) -> GbaMachineArm7tdmiPreparedStaticSpanMemberPayload {
        self.payload(machine).member_payload_at_offset(member_offset)
    }

    #[cfg(test)]
    pub(super) fn allows_span_entry(
        &self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        if !self.has_structural_span_entry(machine) {
            return Ok(false);
        }
        let entry_member = self.payload(machine).member_payload_at_offset(0).span_member();
        self.entry_contract(entry_member, self.runtime_window_lease.cycle_budget())
            .validate_current_execution(machine)
    }

    pub(super) fn has_structural_span_entry(
        &self,
        machine: &GbaMachine,
    ) -> bool {
        if !self.runtime_window_lease.has_cycle_budget() {
            return false;
        }
        let entry_member = self.payload(machine).member_payload_at_offset(0).span_member();
        !entry_member.is_dummy() && entry_member.block_op_offset() == 0
    }

    #[cfg(test)]
    pub(super) fn entry_contract(
        &self,
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        remaining_cycle_budget: u32,
    ) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        GbaMachineArm7tdmiPreparedStaticEntryContract::new_with_instruction_fetch_timing_plan(
            span_member.instruction_address(),
            span_member.execution_mode(),
            span_member.instruction_fetch_timing_plan(),
            remaining_cycle_budget,
            span_member.op_count(),
            span_member.static_exit_program_counter(),
        )
        .with_entry_source_validation(Self::entry_source_validation_for_member(span_member))
    }

    #[cfg(test)]
    fn span_member_run_contract(
        &self,
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        remaining_cycle_budget: u32,
    ) -> GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract {
        let runtime_window_lease = self
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        let entry_contract = self.entry_contract(span_member, remaining_cycle_budget);
        GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract::new(span_member, entry_contract, runtime_window_lease)
    }

    #[cfg(test)]
    pub(super) fn span_member_run_contract_after_span_entry_guard(
        &self,
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        remaining_cycle_budget: u32,
    ) -> GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract {
        let runtime_window_lease = self
            .runtime_window_lease
            .with_cycle_budget(remaining_cycle_budget);
        let entry_contract = self
            .entry_contract(span_member, remaining_cycle_budget)
            .with_entry_source_validation(GbaMachineArm7tdmiPreparedStaticEntrySourceValidation::TrustedSpanFallthrough);
        GbaMachineArm7tdmiPreparedStaticSpanMemberRunContract::new(span_member, entry_contract, runtime_window_lease)
    }

    #[cfg(test)]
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

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanPayload {
    pub(in crate::gba_machine) fn new(
        span: GbaMachineArm7tdmiPreparedExecutionBlockSpan,
        successor_source_after_span_completion: Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource>,
    ) -> Self {
        let backend_choice = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::for_descriptor(span.descriptor());
        let execution_route = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanExecutionRoute::for_span(&span, backend_choice);
        let mut member_payloads = [GbaMachineArm7tdmiPreparedStaticSpanMemberPayload::DUMMY; GBA_ARM7TDMI_PREPARED_EXECUTION_BLOCK_SPAN_INLINE_MEMBER_COUNT];
        let mut register_only = !span.is_empty() && span.count() != 0;
        let mut register_or_control_noop_without_dynamic_control_exit = !span.is_empty() && span.count() != 0;
        let mut register_or_control_noop_op_count = 0_u16;
        let mut member_offset = 0_u16;
        while member_offset < span.count() {
            if let Some(member_payload) = GbaMachineArm7tdmiPreparedStaticSpanMemberPayload::for_span_member_offset(&span, member_offset)
                && let Some(payload_slot) = member_payloads.get_mut(usize::from(member_offset))
            {
                *payload_slot = member_payload;
            }
            let span_member = span.member_at_offset(member_offset);
            if span_member.is_dummy() || span_member.foreground_entry_route() != GbaMachineArm7tdmiPreparedStaticForegroundEntryRoute::RegisterOrSpan {
                register_only = false;
            }
            if span_member.is_dummy() || !span_member.register_or_control_noop_without_dynamic_control_exit() {
                register_or_control_noop_without_dynamic_control_exit = false;
            } else if let Some(next_op_count) = register_or_control_noop_op_count.checked_add(span_member.op_count()) {
                register_or_control_noop_op_count = next_op_count;
            } else {
                register_or_control_noop_without_dynamic_control_exit = false;
            }
            member_offset = member_offset.saturating_add(1);
        }
        Self {
            span,
            backend_choice,
            execution_route,
            successor_source_after_span_completion,
            member_payloads,
            register_only,
            register_or_control_noop_without_dynamic_control_exit,
            register_or_control_noop_op_count,
        }
    }

    pub(in crate::gba_machine) fn is_dummy(self) -> bool {
        self.span.is_empty()
    }

    pub(in crate::gba_machine) const fn is_register_only(&self) -> bool {
        self.register_only
    }

    pub(in crate::gba_machine) const fn is_scalar_sized_register_or_control_only(
        &self,
        scalar_singleton_op_count_floor: u16,
    ) -> bool {
        self.register_or_control_noop_without_dynamic_control_exit && self.register_or_control_noop_op_count < scalar_singleton_op_count_floor
    }

    fn member_payload_at_offset(
        &self,
        member_offset: u16,
    ) -> GbaMachineArm7tdmiPreparedStaticSpanMemberPayload {
        if self.is_dummy() || member_offset >= self.span.count() {
            return GbaMachineArm7tdmiPreparedStaticSpanMemberPayload::DUMMY;
        }
        self.member_payloads
            .get(usize::from(member_offset))
            .copied()
            .unwrap_or(GbaMachineArm7tdmiPreparedStaticSpanMemberPayload::DUMMY)
    }
}

impl GbaMachineArm7tdmiPreparedStaticSpanMemberPayload {
    const DUMMY: Self = Self {
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::DUMMY,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract::DUMMY,
        trusted_static_exit: None,
        successor_source_after_member: None,
    };

    fn for_span_member_offset(
        span: &GbaMachineArm7tdmiPreparedExecutionBlockSpan,
        member_offset: u16,
    ) -> Option<Self> {
        let span_member = span.member_at_offset(member_offset);
        if span_member.is_dummy() {
            return None;
        }
        let successor_offset = member_offset.checked_add(1)?;
        let successor_member = if successor_offset < span.count() {
            span.member_at_offset(successor_offset)
        } else {
            GbaMachineArm7tdmiPreparedExecutionBlockSpanMember::default()
        };
        Some(Self {
            span_member,
            entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract::trusted_execution_block_member_after_entry_guard_with_cycle_budget(span_member, 0),
            trusted_static_exit: trusted_static_exit_for_execution_block_member(span_member),
            successor_source_after_member: Some(GbaMachineArm7tdmiPreparedStaticBlockEntrySource::new_with_entry_member_and_successor_member(
                span_member,
                successor_member,
            )),
        })
    }

    pub(super) const fn span_member(self) -> GbaMachineArm7tdmiPreparedExecutionBlockSpanMember {
        self.span_member
    }

    pub(super) const fn op_count(self) -> u16 {
        self.span_member.op_count()
    }

    pub(super) const fn memory_entry_kind(self) -> GbaMachineArm7tdmiPreparedMemoryEntryKind {
        self.span_member.memory_entry_kind()
    }

    pub(super) const fn prepared_bulk_memory_plan_handle(self) -> ArenaHandle {
        self.span_member.prepared_bulk_memory_plan_handle()
    }

    pub(super) const fn trusted_static_exit(self) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit> {
        self.trusted_static_exit
    }

    pub(super) const fn successor_source_after_member(self) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
        self.successor_source_after_member
    }

    pub(super) const fn entry_contract_with_cycle_budget(
        self,
        cycle_budget: u32,
    ) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        self.entry_contract.with_max_cycle_count(cycle_budget)
    }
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

impl GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanExecutionRoute {
    fn for_span(
        span: &GbaMachineArm7tdmiPreparedExecutionBlockSpan,
        backend_choice: GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice,
    ) -> Self {
        if span.count() <= 1 {
            return Self::Serial;
        }
        match backend_choice {
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::Serial => Self::Serial,
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::DenseMemorySerial => Self::DenseMemorySerial,
        }
    }
}

impl Default for GbaMachineArm7tdmiPreparedStaticEntryContract {
    fn default() -> Self {
        Self::DUMMY
    }
}

impl GbaMachineArm7tdmiPreparedStaticEntryContract {
    pub(super) const DUMMY: Self = Self {
        instruction_address: 0,
        execution_mode: ArmExecutionMode::Arm,
        instruction_fetch_timing_plan: static_instruction_fetch_timing_plan(0, ArmExecutionMode::Arm),
        max_cycle_count: 0,
        op_count: 0,
        static_exit_program_counter: 0,
        entry_source_validation: GbaMachineArm7tdmiPreparedStaticEntrySourceValidation::CurrentExecution,
    };

    #[cfg(test)]
    pub(super) const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_cycle_count: u32,
        op_count: u16,
        static_exit_program_counter: u32,
    ) -> Self {
        Self::new_with_instruction_fetch_timing_plan(
            instruction_address,
            execution_mode,
            static_instruction_fetch_timing_plan(instruction_address, execution_mode),
            max_cycle_count,
            op_count,
            static_exit_program_counter,
        )
    }

    const fn new_with_instruction_fetch_timing_plan(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
        max_cycle_count: u32,
        op_count: u16,
        static_exit_program_counter: u32,
    ) -> Self {
        Self {
            instruction_address,
            execution_mode,
            instruction_fetch_timing_plan,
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
            instruction_address: self.instruction_address,
            execution_mode: self.execution_mode,
            instruction_fetch_timing_plan: self.instruction_fetch_timing_plan,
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
            instruction_address: self.instruction_address,
            execution_mode: self.execution_mode,
            instruction_fetch_timing_plan: self.instruction_fetch_timing_plan,
            max_cycle_count: self.max_cycle_count,
            op_count,
            static_exit_program_counter,
            entry_source_validation: self.entry_source_validation,
        }
    }

    pub(super) const fn with_max_cycle_count(
        self,
        max_cycle_count: u32,
    ) -> Self {
        Self {
            instruction_address: self.instruction_address,
            execution_mode: self.execution_mode,
            instruction_fetch_timing_plan: self.instruction_fetch_timing_plan,
            max_cycle_count,
            op_count: self.op_count,
            static_exit_program_counter: self.static_exit_program_counter,
            entry_source_validation: self.entry_source_validation,
        }
    }

    pub(super) const fn trusted_execution_block_member_after_entry_guard_with_cycle_budget(
        span_member: GbaMachineArm7tdmiPreparedExecutionBlockSpanMember,
        cycle_budget: u32,
    ) -> Self {
        Self::new_with_instruction_fetch_timing_plan(
            span_member.instruction_address(),
            span_member.execution_mode(),
            span_member.instruction_fetch_timing_plan(),
            cycle_budget,
            span_member.op_count(),
            span_member.static_exit_program_counter(),
        )
        .with_entry_source_validation(GbaMachineArm7tdmiPreparedStaticEntrySourceValidation::TrustedSpanFallthrough)
    }

    pub(super) const fn instruction_address(&self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn execution_mode(&self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(super) const fn instruction_fetch_timing_plan(&self) -> GbaMachineArm7tdmiInstructionFetchTimingPlan {
        self.instruction_fetch_timing_plan
    }

    pub(super) const fn max_cycle_count(&self) -> u32 {
        self.max_cycle_count
    }

    pub(super) const fn op_count(&self) -> u16 {
        self.op_count
    }

    pub(super) const fn static_exit_program_counter(&self) -> u32 {
        self.static_exit_program_counter
    }

    const fn requires_current_execution_source_validation(&self) -> bool {
        self.entry_source_validation
            .requires_current_execution_source_validation()
    }

    #[cfg(any(test, debug_assertions))]
    pub(super) const fn prepared_execution_image_entry_with_descriptor_instruction_count(
        &self,
        backend_kind: GbaMachineArm7tdmiPreparedExecutionBackendKind,
        descriptor_instruction_count: u16,
        exit_kind: GbaMachineArm7tdmiPreparedExecutionExitKind,
    ) -> GbaMachineArm7tdmiPreparedExecutionImageEntry {
        GbaMachineArm7tdmiPreparedExecutionImageEntry::from_static_entry_contract_with_descriptor_instruction_count(
            backend_kind,
            *self,
            descriptor_instruction_count,
            exit_kind,
        )
    }

    pub(super) fn validate_current_execution(
        &self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        if !self.requires_current_execution_source_validation() {
            return Ok(true);
        }

        self.matches_current_execution_source(machine)
    }

    pub(super) fn matches_current_execution_source(
        &self,
        machine: &GbaMachine,
    ) -> Result<bool, DolrusError> {
        let execution_mode = machine
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        if execution_mode != self.execution_mode() {
            return Ok(false);
        }
        Ok(instruction_address_for_execution(&machine.arm7tdmi_register_file, execution_mode)? == self.instruction_address())
    }

    pub(super) fn source_for_op_index(
        &self,
        op_index: u16,
    ) -> Result<GbaMachineArm7tdmiStandardExecutionSource, DolrusError> {
        Ok(GbaMachineArm7tdmiStandardExecutionSource::new(
            self.instruction_address_for_op_index(op_index)?,
            self.execution_mode(),
        ))
    }

    pub(super) fn instruction_address_for_op_index(
        &self,
        op_index: u16,
    ) -> Result<u32, DolrusError> {
        static_instruction_address_for_op(self.instruction_address(), self.execution_mode(), u32::from(op_index))
    }

    pub(super) fn instruction_fetch_timing_plan_for_op_index(
        &self,
        op_index: u16,
    ) -> Result<GbaMachineArm7tdmiInstructionFetchTimingPlan, DolrusError> {
        if op_index == 0 {
            return Ok(self.instruction_fetch_timing_plan());
        }
        Ok(static_instruction_fetch_timing_plan(
            self.instruction_address_for_op_index(op_index)?,
            self.execution_mode(),
        ))
    }

    pub(super) fn validate_static_exit(
        &self,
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
        &self,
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
        GbaMachineArm7tdmiExecutableEffectBlockTable, GbaMachineArm7tdmiPreparedExecutionBlockSpan, GbaMachineArm7tdmiPreparedMemoryEntryKind,
    };
    use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;

    #[test]
    fn span_member_contracts_validate_entry_until_span_entry_guard_has_run() {
        let span_run_contract = GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanRunContract::new(
            GbaMachineArm7tdmiPreparedExecutionBlockSpan::new(ArenaHandle::new(1, 4), 2),
            GbaMachineArm7tdmiPreparedRuntimeWindowLease::for_static_region(16),
        );
        let machine = GbaMachine::new().unwrap();
        let span = span_run_contract.span(&machine);

        assert_eq!(
            span_run_contract.backend_choice(&machine),
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::Serial
        );
        assert_eq!(
            span_run_contract.execution_route(&machine),
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanExecutionRoute::Serial
        );

        let entry_member_contract = *span_run_contract
            .span_member_run_contract(span.member_at_offset(0), 16)
            .entry_contract();
        let fallthrough_member_contract = *span_run_contract
            .span_member_run_contract(span.member_at_offset(1), 14)
            .entry_contract();
        let guarded_entry_member_contract = *span_run_contract
            .span_member_run_contract_after_span_entry_guard(span.member_at_offset(0), 16)
            .entry_contract();

        assert!(entry_member_contract.requires_current_execution_source_validation());
        assert!(!fallthrough_member_contract.requires_current_execution_source_validation());
        assert!(!guarded_entry_member_contract.requires_current_execution_source_validation());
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
        let machine = GbaMachine::new().unwrap();

        assert_eq!(
            span_run_contract.backend_choice(&machine),
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanBackendChoice::DenseMemorySerial
        );
        assert_eq!(
            span_run_contract.execution_route(&machine),
            GbaMachineArm7tdmiPreparedStaticExecutionBlockSpanExecutionRoute::DenseMemorySerial
        );
    }
}
