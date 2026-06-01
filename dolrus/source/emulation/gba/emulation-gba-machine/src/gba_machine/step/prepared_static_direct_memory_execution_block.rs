use common_errors::DolrusError;
use common_types::ArenaHandle;
use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract};

use crate::gba_machine::GbaMachine;
use crate::gba_machine::arm7tdmi_active_block_tail::GbaMachineArm7tdmiActiveBlockTailRunStep;
use crate::gba_machine::arm7tdmi_effect_block::{
    GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload, GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute, GbaMachineArm7tdmiPreparedMemoryEntryKind,
};
use crate::gba_machine::arm7tdmi_instruction_addressing::instruction_address_for_execution;
use crate::gba_machine::arm7tdmi_prepared_direct_memory_backend::{
    GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart, prepared_static_thumb_direct_memory_poll_loop_entry_is_supported,
};
use crate::gba_machine::arm7tdmi_prepared_runtime_window_lease::GbaMachineArm7tdmiPreparedRuntimeWindowLease;
use crate::gba_machine::arm7tdmi_prepared_static_entry_contract::{
    GbaMachineArm7tdmiPreparedStaticBlockEntrySource, GbaMachineArm7tdmiPreparedStaticEntryContract,
};
use crate::gba_machine::arm7tdmi_prepared_static_execution_block_trusted_exit::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit, trusted_static_exit_for_execution_block_member,
};
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason, GbaMachineArm7tdmiPreparedRuntimeSuppressionReason,
};

use super::prepared_static_execution_block_run_facts::{
    GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts, record_prepared_static_execution_block_entry_run_facts,
};
use super::prepared_static_execution_block_run_step::GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract {
    #[cfg(test)]
    payload_handle: ArenaHandle,
    payload: GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockPayload,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::gba_machine) struct GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockPayload {
    entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    exit_contract: EffectGraphPreparedExitContract,
    #[cfg(test)]
    prepared_direct_memory_payload_handle: ArenaHandle,
    direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute,
    trusted_static_exit: Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>,
    supports_thumb_direct_memory_poll_loop: bool,
    op_count: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource {
    head_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    exit_contract: EffectGraphPreparedExitContract,
    direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
    start: GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart,
    instruction_address: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailRunContract {
    tail_source: GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource,
    runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
}

impl GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource {
    pub(super) const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub(super) const fn execution_mode(self) -> emulation_arm_core::ArmExecutionMode {
        self.head_source.execution_mode()
    }

    fn new(
        head_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
        entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
        direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload,
        start: GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart,
        instruction_address: u32,
    ) -> Self {
        Self {
            head_source,
            entry_contract,
            memory_effect_layout,
            exit_contract,
            direct_memory_payload,
            start,
            instruction_address,
        }
    }

    pub(super) const fn head_source(self) -> GbaMachineArm7tdmiPreparedStaticBlockEntrySource {
        self.head_source
    }

    const fn start(self) -> GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart {
        self.start
    }

    fn entry_contract(
        self,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        self.entry_contract
            .with_max_cycle_count(runtime_window_lease.cycle_budget())
    }

    pub(super) fn continuation_for_current_execution(
        self,
        machine: &GbaMachine,
    ) -> Result<Option<Self>, DolrusError> {
        let (instruction_address, execution_mode) = current_execution_address_and_mode(machine)?;
        if execution_mode != self.execution_mode() {
            return Ok(None);
        }
        Ok(self.tail_source_for_instruction_address(instruction_address))
    }

    fn tail_source_for_instruction_address(
        self,
        instruction_address: u32,
    ) -> Option<Self> {
        let head_instruction_address = self.head_source.instruction_address();
        let start = if instruction_address == head_instruction_address.wrapping_add(2) {
            GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::CompareTail
        } else if instruction_address == head_instruction_address.wrapping_add(4) {
            GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::TerminalBranchTail
        } else {
            return None;
        };
        Some(Self {
            start,
            instruction_address,
            ..self
        })
    }
}

impl Default for GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockPayload {
    fn default() -> Self {
        Self {
            entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource::default(),
            entry_contract: GbaMachineArm7tdmiPreparedStaticEntryContract::DUMMY,
            memory_effect_layout: EffectGraphMemoryEffectLayout::default(),
            exit_contract: EffectGraphPreparedExitContract::none(),
            #[cfg(test)]
            prepared_direct_memory_payload_handle: ArenaHandle::dummy(),
            direct_memory_payload: GbaMachineArm7tdmiPreparedDirectMemoryEffectPayload::default(),
            direct_memory_payload_route: GbaMachineArm7tdmiPreparedDirectMemoryPayloadRoute::default(),
            trusted_static_exit: None,
            supports_thumb_direct_memory_poll_loop: false,
            op_count: 0,
        }
    }
}

impl GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockPayload {
    pub(in crate::gba_machine) const fn is_dummy(&self) -> bool {
        self.op_count == 0
    }

    fn from_entry_source_after_entry_source_guard(
        machine: &GbaMachine,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    ) -> Option<Self> {
        let entry_member = entry_source.entry_member();
        if entry_member.is_dummy()
            || entry_member.block_op_offset() != 0
            || entry_member.memory_entry_kind() != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory
        {
            return None;
        }

        let op_count = entry_member.op_count();
        if op_count == 0 {
            return None;
        }
        let entry_contract = GbaMachineArm7tdmiPreparedStaticEntryContract::trusted_execution_block_member_after_entry_guard_with_cycle_budget(entry_member, 0);
        let memory_effect_layout = entry_member.memory_effect_layout();
        let exit_contract = entry_member.exit_contract();
        let prepared_direct_memory_payload_handle = entry_member.prepared_direct_memory_payload_handle();
        let direct_memory_payload = machine.prepared_direct_memory_effect_payload_for_payload_handle(prepared_direct_memory_payload_handle);
        let supports_thumb_direct_memory_poll_loop = prepared_static_thumb_direct_memory_poll_loop_entry_is_supported(
            entry_contract.with_max_cycle_count(1),
            memory_effect_layout,
            direct_memory_payload,
            exit_contract,
        );
        let trusted_static_exit = trusted_static_exit_for_execution_block_member(entry_member);
        let successor_source_after_entry_completion = if entry_source.can_extend_span() {
            machine.static_prepared_execution_block_successor_source_for_member(entry_member)
        } else {
            None
        };

        Some(Self {
            entry_source,
            entry_contract,
            memory_effect_layout,
            exit_contract,
            #[cfg(test)]
            prepared_direct_memory_payload_handle,
            direct_memory_payload,
            direct_memory_payload_route: entry_member.direct_memory_payload_route(),
            trusted_static_exit: trusted_static_exit.map(|trusted_static_exit| {
                successor_source_after_entry_completion
                    .filter(|successor_source| {
                        successor_source.instruction_address() == trusted_static_exit.instruction_address()
                            && successor_source.execution_mode() == trusted_static_exit.execution_mode()
                    })
                    .map_or(trusted_static_exit, |successor_source| {
                        trusted_static_exit.with_successor_source(successor_source)
                    })
            }),
            supports_thumb_direct_memory_poll_loop,
            op_count,
        })
    }

    const fn supports_thumb_direct_memory_poll_loop(&self) -> bool {
        self.supports_thumb_direct_memory_poll_loop
    }

    fn entry_contract(
        &self,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> GbaMachineArm7tdmiPreparedStaticEntryContract {
        self.entry_contract
            .with_max_cycle_count(runtime_window_lease.cycle_budget())
    }

    fn trusted_static_exit_for_run(
        &self,
        machine: &GbaMachine,
        prepared_run_step: &GbaMachineArm7tdmiActiveBlockTailRunStep,
    ) -> Result<(Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>, u16), DolrusError> {
        if prepared_run_step.executed_instruction_count() == u32::from(self.op_count) {
            if self.trusted_static_exit.is_some() {
                return Ok((self.trusted_static_exit, self.op_count));
            }
            let (instruction_address, execution_mode) = current_execution_address_and_mode(machine)?;
            return Ok((
                trusted_static_exit_for_direct_memory_current_successor(machine, instruction_address, execution_mode),
                self.op_count,
            ));
        }
        let (instruction_address, execution_mode) = current_execution_address_and_mode(machine)?;
        let Ok(executed_instruction_count) = u16::try_from(prepared_run_step.executed_instruction_count()) else {
            return Ok((None, self.op_count));
        };
        if instruction_address != self.entry_source.instruction_address() || execution_mode != self.entry_source.execution_mode() {
            return Ok((
                trusted_static_exit_for_direct_memory_current_successor(machine, instruction_address, execution_mode),
                executed_instruction_count,
            ));
        }
        let static_exit_program_counter = self.entry_source.instruction_address().wrapping_add(
            self.entry_source
                .execution_mode()
                .instruction_width_bytes()
                .wrapping_mul(2),
        );
        let trusted_static_exit =
            GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit::new(static_exit_program_counter, self.entry_source.execution_mode())
                .with_successor_source(self.entry_source);
        Ok((Some(trusted_static_exit), executed_instruction_count))
    }
}

pub(super) fn prepared_static_direct_memory_source_supports_thumb_poll_loop(
    machine: &GbaMachine,
    entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> bool {
    let entry_member = entry_source.entry_member();
    if entry_member.is_dummy() || entry_member.memory_entry_kind() != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory {
        return false;
    }
    let execution_payload_handle = entry_member.prepared_direct_memory_execution_payload_handle();
    if execution_payload_handle.is_dummy() {
        return false;
    }
    let execution_payload = machine.prepared_static_direct_memory_execution_block_payload_ref_for_handle(execution_payload_handle);
    !execution_payload.is_dummy() && execution_payload.supports_thumb_direct_memory_poll_loop()
}

impl GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract {
    pub(super) fn from_payload_handle(
        machine: &GbaMachine,
        payload_handle: ArenaHandle,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        if payload_handle.is_dummy() || !runtime_window_lease.has_cycle_budget() {
            return None;
        }
        let payload = *machine.prepared_static_direct_memory_execution_block_payload_ref_for_handle(payload_handle);
        if payload.is_dummy() {
            return None;
        }
        Some(Self {
            #[cfg(test)]
            payload_handle,
            payload,
            runtime_window_lease,
        })
    }

    #[cfg(test)]
    pub(super) const fn has_cached_payload_handle(&self) -> bool {
        !self.payload_handle.is_dummy()
    }

    #[cfg(test)]
    pub(super) const fn has_uncached_inline_payload(&self) -> bool {
        false
    }

    const fn payload(&self) -> GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockPayload {
        self.payload
    }
}

impl GbaMachine {
    pub(in crate::gba_machine) fn reset_prepared_static_direct_memory_execution_block_payloads(&mut self) {
        self.arm7tdmi_prepared_static_direct_memory_execution_block_payload_arena
            .reset();
    }

    pub(in crate::gba_machine) fn prepared_static_direct_memory_execution_block_payload_ref_for_handle(
        &self,
        payload_handle: ArenaHandle,
    ) -> &GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockPayload {
        self.arm7tdmi_prepared_static_direct_memory_execution_block_payload_arena
            .get(payload_handle)
    }

    pub(in crate::gba_machine) fn record_prepared_static_direct_memory_execution_block_payload_for_source(
        &mut self,
        entry_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
    ) -> ArenaHandle {
        let Some(payload) = GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockPayload::from_entry_source_after_entry_source_guard(self, entry_source)
        else {
            return ArenaHandle::dummy();
        };
        if payload.is_dummy() {
            return ArenaHandle::dummy();
        }
        self.arm7tdmi_prepared_static_direct_memory_execution_block_payload_arena
            .insert(payload)
    }

    pub(in crate::gba_machine) fn reserve_prepared_static_direct_memory_execution_block_payload_capacity(
        &mut self,
        additional_payload_count: usize,
    ) {
        self.arm7tdmi_prepared_static_direct_memory_execution_block_payload_arena
            .ensure_min_capacity(
                self.arm7tdmi_prepared_static_direct_memory_execution_block_payload_arena
                    .len()
                    .saturating_add(additional_payload_count),
            );
    }
}

impl GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailRunContract {
    pub(super) fn from_tail_source(
        tail_source: GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource,
        runtime_window_lease: GbaMachineArm7tdmiPreparedRuntimeWindowLease,
    ) -> Option<Self> {
        if !runtime_window_lease.has_cycle_budget() {
            return None;
        }
        Some(Self {
            tail_source,
            runtime_window_lease,
        })
    }
}

pub(super) fn prepared_static_direct_memory_poll_tail_source_for_execution_address(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource> {
    prepared_static_direct_memory_poll_tail_source_for_execution_address_with_miss_reasons(machine, instruction_address, execution_mode).0
}

pub(super) fn prepared_static_direct_memory_poll_tail_source_for_execution_address_with_miss_reasons(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> (
    Option<GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource>,
    Option<GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason>,
    Option<GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason>,
) {
    if execution_mode != emulation_arm_core::ArmExecutionMode::Thumb {
        return (None, Some(GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::NonThumb), None);
    }
    let compare_tail_miss_reason = match prepared_static_direct_memory_poll_tail_source_for_head_delta(
        machine,
        instruction_address,
        2,
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::CompareTail,
    ) {
        Ok(compare_tail_source) => return (Some(compare_tail_source), None, None),
        Err(compare_tail_miss_reason) => compare_tail_miss_reason,
    };
    let terminal_tail_miss_reason = match prepared_static_direct_memory_poll_tail_source_for_head_delta(
        machine,
        instruction_address,
        4,
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::TerminalBranchTail,
    ) {
        Ok(terminal_tail_source) => return (Some(terminal_tail_source), None, None),
        Err(terminal_tail_miss_reason) => terminal_tail_miss_reason,
    };

    (None, Some(compare_tail_miss_reason), Some(terminal_tail_miss_reason))
}

fn prepared_static_direct_memory_poll_tail_source_for_head_delta(
    machine: &mut GbaMachine,
    instruction_address: u32,
    head_delta: u32,
    start: GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart,
) -> Result<GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource, GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason> {
    let head_instruction_address = instruction_address
        .checked_sub(head_delta)
        .ok_or_else(|| prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_address_underflow(start))?;
    let head_runtime_suppression =
        machine.prepared_static_runtime_suppression_for_execution_address(head_instruction_address, emulation_arm_core::ArmExecutionMode::Thumb);
    if head_runtime_suppression.is_suppressed() && !prepared_static_direct_memory_poll_tail_can_reopen_head_suppression(head_runtime_suppression) {
        return Err(prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_runtime_suppressed(start));
    }
    let head_source = cached_prepared_static_direct_memory_poll_tail_head_source(machine, head_instruction_address).or_else(|| {
        let execution_block_handle =
            machine.execution_block_handle_for_execution_address(head_instruction_address, emulation_arm_core::ArmExecutionMode::Thumb);
        machine.static_prepared_execution_block_entry_source_for_execution_block_handle(
            head_instruction_address,
            emulation_arm_core::ArmExecutionMode::Thumb,
            execution_block_handle,
        )
    });
    let Some(head_source) = head_source else {
        return Err(prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_head_source_missing(start));
    };
    let entry_member = head_source.entry_member();
    if entry_member.is_dummy() || entry_member.memory_entry_kind() != GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory {
        return Err(prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_head_entry_not_direct_memory(start));
    }
    let execution_payload_handle = entry_member.prepared_direct_memory_execution_payload_handle();
    if execution_payload_handle.is_dummy() {
        return Err(prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_execution_payload_missing(
            start,
        ));
    }
    let execution_payload = *machine.prepared_static_direct_memory_execution_block_payload_ref_for_handle(execution_payload_handle);
    if execution_payload.is_dummy() {
        return Err(prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_execution_payload_missing(
            start,
        ));
    }
    if !execution_payload.supports_thumb_direct_memory_poll_loop() {
        return Err(prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_execution_payload_unsupported(start));
    }
    *machine.arm7tdmi_cached_prepared_static_source = head_source;
    Ok(GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource::new(
        head_source,
        execution_payload.entry_contract,
        execution_payload.memory_effect_layout,
        execution_payload.exit_contract,
        execution_payload.direct_memory_payload,
        start,
        instruction_address,
    ))
}

fn prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_address_underflow(
    start: GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart
) -> GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason {
    match start {
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::CompareTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareHeadAddressUnderflow
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::TerminalBranchTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::TerminalHeadAddressUnderflow
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareHeadAddressUnderflow
        }
    }
}

fn prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_runtime_suppressed(
    start: GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart
) -> GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason {
    match start {
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::CompareTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareHeadRuntimeSuppressed
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::TerminalBranchTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::TerminalHeadRuntimeSuppressed
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareHeadRuntimeSuppressed
        }
    }
}

fn prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_head_source_missing(
    start: GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart
) -> GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason {
    match start {
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::CompareTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareHeadSourceMissing
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::TerminalBranchTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::TerminalHeadSourceMissing
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareHeadSourceMissing
        }
    }
}

fn prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_head_entry_not_direct_memory(
    start: GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart
) -> GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason {
    match start {
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::CompareTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareHeadEntryNotDirectMemory
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::TerminalBranchTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::TerminalHeadEntryNotDirectMemory
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareHeadEntryNotDirectMemory
        }
    }
}

fn prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_execution_payload_missing(
    start: GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart
) -> GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason {
    match start {
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::CompareTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareExecutionPayloadMissing
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::TerminalBranchTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::TerminalExecutionPayloadMissing
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareExecutionPayloadMissing
        }
    }
}

fn prepared_static_direct_memory_poll_tail_lookup_miss_reason_for_start_execution_payload_unsupported(
    start: GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart
) -> GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason {
    match start {
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::CompareTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareExecutionPayloadUnsupported
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::TerminalBranchTail => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::TerminalExecutionPayloadUnsupported
        }
        GbaMachineArm7tdmiPreparedStaticThumbDirectMemoryPollLoopStart::Entry => {
            GbaMachineArm7tdmiPreparedDirectMemoryPollTailLookupMissReason::CompareExecutionPayloadUnsupported
        }
    }
}

fn cached_prepared_static_direct_memory_poll_tail_head_source(
    machine: &GbaMachine,
    head_instruction_address: u32,
) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
    let head_source = *machine.arm7tdmi_cached_prepared_static_source;
    if head_source.is_dummy()
        || head_source.instruction_address() != head_instruction_address
        || head_source.execution_mode() != emulation_arm_core::ArmExecutionMode::Thumb
        || head_source.execution_block_handle().is_dummy()
    {
        return None;
    }
    let entry_member = head_source.entry_member();
    if entry_member.is_dummy() || entry_member.execution_block_handle() != head_source.execution_block_handle() {
        return None;
    }
    Some(head_source)
}

fn prepared_static_direct_memory_poll_tail_can_reopen_head_suppression(
    head_runtime_suppression: crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedStaticRuntimeSuppression
) -> bool {
    head_runtime_suppression
        .source()
        .is_some_and(|suppression_source| {
            matches!(
                suppression_source.reason(),
                GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined
                    | GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::CycleBudget
                    | GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::RuntimeGuard
                    | GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::ExecutionBlockMissing
            )
        })
}

pub(super) fn execute_prepared_static_direct_memory_poll_tail_run(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let tail_source = run_contract.tail_source;
    let entry_contract = tail_source.entry_contract(run_contract.runtime_window_lease);
    let Some(prepared_run_step) = machine.try_execute_prepared_static_known_thumb_direct_memory_poll_loop_tail_entry_run(
        entry_contract,
        tail_source.memory_effect_layout,
        tail_source.direct_memory_payload,
        tail_source.exit_contract,
        tail_source.start(),
    )?
    else {
        return Ok(None);
    };
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    let trusted_static_exit = trusted_static_exit_for_direct_memory_poll_tail_current_successor(machine, tail_source)?;
    record_prepared_static_execution_block_entry_run_facts(
        machine,
        &mut run_facts,
        entry_contract,
        &prepared_run_step,
        trusted_static_exit,
        prepared_run_step.executed_instruction_count() as u16,
    )?;
    if !run_facts.has_executed() {
        return Ok(None);
    }
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}

fn trusted_static_exit_for_direct_memory_poll_tail_current_successor(
    machine: &GbaMachine,
    tail_source: GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit>, DolrusError> {
    let (instruction_address, execution_mode) = current_execution_address_and_mode(machine)?;
    let head_source = tail_source.head_source();
    if instruction_address == head_source.instruction_address() && execution_mode == head_source.execution_mode() {
        let static_exit_program_counter = instruction_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2));
        return Ok(Some(
            GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit::new(static_exit_program_counter, execution_mode).with_successor_source(head_source),
        ));
    }
    Ok(trusted_static_exit_for_direct_memory_current_successor(
        machine,
        instruction_address,
        execution_mode,
    ))
}

fn trusted_static_exit_for_direct_memory_current_successor(
    machine: &GbaMachine,
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit> {
    if machine.prepared_static_runtime_is_suppressed_for_execution_address(instruction_address, execution_mode) {
        return None;
    }
    if let Some(successor_source) = cached_direct_memory_trusted_successor_source(machine, instruction_address, execution_mode) {
        let static_exit_program_counter = instruction_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2));
        return Some(
            GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit::new(static_exit_program_counter, execution_mode).with_successor_source(successor_source),
        );
    }
    let execution_block_handle = machine.execution_block_handle_for_execution_address(instruction_address, execution_mode);
    let successor_source =
        machine.static_prepared_execution_block_entry_source_for_execution_block_handle(instruction_address, execution_mode, execution_block_handle)?;
    let static_exit_program_counter = instruction_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2));
    Some(GbaMachineArm7tdmiPreparedStaticExecutionBlockTrustedExit::new(static_exit_program_counter, execution_mode).with_successor_source(successor_source))
}

fn current_execution_address_and_mode(machine: &GbaMachine) -> Result<(u32, emulation_arm_core::ArmExecutionMode), DolrusError> {
    let execution_mode = machine
        .arm7tdmi_register_file
        .program_status_register()
        .execution_mode();
    Ok((
        instruction_address_for_execution(&machine.arm7tdmi_register_file, execution_mode)?,
        execution_mode,
    ))
}

fn cached_direct_memory_trusted_successor_source(
    machine: &GbaMachine,
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
    let successor_source = *machine.arm7tdmi_cached_prepared_static_source;
    if successor_source.is_dummy() || successor_source.instruction_address() != instruction_address || successor_source.execution_mode() != execution_mode {
        return None;
    }
    let entry_member = successor_source.entry_member();
    if successor_source.execution_block_handle().is_dummy()
        || entry_member.is_dummy()
        || entry_member.execution_block_handle() != successor_source.execution_block_handle()
    {
        return None;
    }
    Some(successor_source)
}

pub(super) fn execute_prepared_static_direct_memory_execution_block_run_after_entry_source_guard(
    machine: &mut GbaMachine,
    run_contract: &GbaMachineArm7tdmiPreparedStaticDirectMemoryExecutionBlockRunContract,
) -> Result<Option<GbaMachineArm7tdmiPreparedStaticExecutionBlockRunStep>, DolrusError> {
    let payload = run_contract.payload();
    let entry_contract = payload.entry_contract(run_contract.runtime_window_lease);
    let Some(prepared_run_step) = machine.execute_prepared_static_direct_memory_entry_run_with_payload(
        entry_contract,
        payload.memory_effect_layout,
        payload.exit_contract,
        payload.direct_memory_payload,
        payload.direct_memory_payload_route,
        payload.supports_thumb_direct_memory_poll_loop,
    )?
    else {
        return Ok(None);
    };
    let (trusted_static_exit, member_op_count) = payload.trusted_static_exit_for_run(machine, &prepared_run_step)?;
    let mut run_facts = GbaMachineArm7tdmiPreparedStaticExecutionBlockRunFacts::default();
    record_prepared_static_execution_block_entry_run_facts(
        machine,
        &mut run_facts,
        entry_contract,
        &prepared_run_step,
        trusted_static_exit,
        member_op_count,
    )?;
    if !run_facts.has_executed() {
        return Ok(None);
    }
    run_facts.record_performance_counters(machine);
    Ok(Some(run_facts.into_run_step()))
}
