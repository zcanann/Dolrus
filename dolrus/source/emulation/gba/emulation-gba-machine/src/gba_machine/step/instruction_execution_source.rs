use crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionStep;
use crate::gba_machine_arm7tdmi_performance_counters::{
    GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason, GbaMachineArm7tdmiPreparedRuntimeSuppressionReason,
    GbaMachineArm7tdmiPreparedRuntimeSuppressionSource, GbaMachineArm7tdmiPreparedStaticLookupMissSource,
};
use common_types::ArenaHandle;

use crate::gba_machine::arm7tdmi_effect_block::GbaMachineArm7tdmiPreparedStaticRuntimeSuppression;

use super::prepared_static_direct_memory_execution_block::{
    GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource, prepared_static_direct_memory_poll_tail_source_for_execution_address,
    prepared_static_direct_memory_poll_tail_source_for_execution_address_with_miss_reasons,
};
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiInstructionExecutionSource {
    Standard,
    StandardWithPosition(GbaMachineArm7tdmiStandardExecutionSource),
    ActiveBlockTail(GbaMachineArm7tdmiActiveBlockTailCursor),
    TrustedActiveBlockTail(GbaMachineArm7tdmiActiveBlockTailCursor),
    PreparedStaticBlockEntry(GbaMachineArm7tdmiPreparedStaticBlockEntrySource),
    #[cfg_attr(any(test, debug_assertions), allow(dead_code))]
    PreparedStaticBlockEntryAfterCurrentExecutionGuard(GbaMachineArm7tdmiPreparedStaticBlockEntrySource),
    PreparedStaticDirectMemoryPollTail(GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource),
    #[cfg_attr(any(test, debug_assertions), allow(dead_code))]
    PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource),
    RuntimeSafeActiveBlockTail {
        cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
        remaining_op_count: u16,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiPreparedStaticLookupRecording {
    #[cfg(test)]
    RecordHitAndMiss,
    RecordMissOnly,
    Silent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiPreparedStaticLookupMiss {
    NonStaticAddress,
    RuntimeSuppressed(GbaMachineArm7tdmiPreparedStaticRuntimeSuppression),
    ExecutionBlockMissing,
    PreparedEntryEmpty,
}

impl GbaMachineArm7tdmiPreparedStaticLookupRecording {
    #[cfg(test)]
    const fn records_hit(self) -> bool {
        match self {
            Self::RecordHitAndMiss => true,
            _ => false,
        }
    }

    const fn records_miss(self) -> bool {
        match self {
            #[cfg(test)]
            Self::RecordHitAndMiss => true,
            Self::RecordMissOnly => true,
            Self::Silent => false,
        }
    }

    const fn records_non_static_miss(self) -> bool {
        match self {
            #[cfg(test)]
            Self::RecordHitAndMiss => true,
            _ => false,
        }
    }

    const fn records_runtime_suppressed_miss(self) -> bool {
        match self {
            #[cfg(test)]
            Self::RecordHitAndMiss => true,
            _ => false,
        }
    }

    const fn is_silent(self) -> bool {
        matches!(self, Self::Silent)
    }
}

impl GbaMachineArm7tdmiInstructionExecutionSource {
    pub(super) const fn prepared_static_block_entry_source(self) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
        match self {
            Self::PreparedStaticBlockEntry(prepared_static_source) | Self::PreparedStaticBlockEntryAfterCurrentExecutionGuard(prepared_static_source) => {
                Some(prepared_static_source)
            }
            _ => None,
        }
    }

    pub(super) const fn after_current_execution_guard(self) -> Self {
        #[cfg(any(test, debug_assertions))]
        {
            self
        }
        #[cfg(not(any(test, debug_assertions)))]
        match self {
            Self::PreparedStaticBlockEntry(prepared_static_source) => Self::PreparedStaticBlockEntryAfterCurrentExecutionGuard(prepared_static_source),
            Self::PreparedStaticDirectMemoryPollTail(poll_tail_source) => Self::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(poll_tail_source),
            _ => self,
        }
    }

    pub(super) const fn has_current_execution_guard(self) -> bool {
        matches!(
            self,
            Self::PreparedStaticBlockEntryAfterCurrentExecutionGuard(_) | Self::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(_)
        )
    }

    pub(super) const fn prepared_static_direct_memory_poll_tail_source(self) -> Option<GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource> {
        match self {
            Self::PreparedStaticDirectMemoryPollTail(poll_tail_source)
            | Self::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(poll_tail_source) => Some(poll_tail_source),
            _ => None,
        }
    }

    pub(super) const fn effect_graph_refinement_sample_source(self) -> Option<(u32, ArmExecutionMode)> {
        match self {
            Self::Standard => None,
            Self::StandardWithPosition(standard_execution_source) => {
                Some((standard_execution_source.instruction_address(), standard_execution_source.execution_mode()))
            }
            Self::ActiveBlockTail(cursor) | Self::TrustedActiveBlockTail(cursor) => Some((cursor.instruction_address(), cursor.execution_mode())),
            Self::PreparedStaticBlockEntry(prepared_static_source) | Self::PreparedStaticBlockEntryAfterCurrentExecutionGuard(prepared_static_source) => {
                Some((prepared_static_source.instruction_address(), prepared_static_source.execution_mode()))
            }
            Self::PreparedStaticDirectMemoryPollTail(tail_source) | Self::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(tail_source) => {
                Some((tail_source.instruction_address(), tail_source.execution_mode()))
            }
            Self::RuntimeSafeActiveBlockTail { cursor, .. } => Some((cursor.instruction_address(), cursor.execution_mode())),
        }
    }
}

fn record_runtime_suppressed_prepared_static_activation_miss(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    runtime_suppression: GbaMachineArm7tdmiPreparedStaticRuntimeSuppression,
) {
    if !machine.arm7tdmi_performance_counters.enabled() {
        return;
    }
    machine
        .arm7tdmi_performance_counters
        .record_prepared_effect_block_entry_lookup(0);
    machine
        .arm7tdmi_performance_counters
        .record_prepared_effect_block_entry_activation_miss(
            GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::RuntimeSuppressed,
            execution_mode,
            instruction_address,
        );
    if let Some(suppression_source) = runtime_suppression.source() {
        machine
            .arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_runtime_suppression_source(suppression_source, execution_mode, instruction_address);
    }
}

#[cfg(test)]
fn should_record_prepared_static_lookup_hit(
    machine: &GbaMachine,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
) -> bool {
    lookup_recording.records_hit() && machine.arm7tdmi_performance_counters.enabled()
}

#[cfg(test)]
fn record_prepared_static_lookup_hit_for_diagnostics(
    machine: &mut GbaMachine,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
    hit_op_count: u16,
) {
    if should_record_prepared_static_lookup_hit(machine, lookup_recording) {
        machine
            .arm7tdmi_performance_counters
            .record_prepared_effect_block_entry_lookup(hit_op_count);
    }
}

#[cfg(not(test))]
fn record_prepared_static_lookup_hit_for_diagnostics(
    _machine: &mut GbaMachine,
    _lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
    _hit_op_count: u16,
) {
}

fn record_prepared_static_lookup_miss(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
    lookup_miss: GbaMachineArm7tdmiPreparedStaticLookupMiss,
    miss_source: GbaMachineArm7tdmiPreparedStaticLookupMissSource,
) {
    if !lookup_recording.records_miss() {
        return;
    }
    if lookup_miss == GbaMachineArm7tdmiPreparedStaticLookupMiss::NonStaticAddress && !lookup_recording.records_non_static_miss() {
        return;
    }
    if matches!(lookup_miss, GbaMachineArm7tdmiPreparedStaticLookupMiss::RuntimeSuppressed(_)) && !lookup_recording.records_runtime_suppressed_miss() {
        return;
    }
    let record_miss_counters = machine.arm7tdmi_performance_counters.enabled();
    if record_miss_counters {
        machine
            .arm7tdmi_performance_counters
            .record_prepared_static_lookup_miss_source(miss_source);
    }

    match lookup_miss {
        GbaMachineArm7tdmiPreparedStaticLookupMiss::RuntimeSuppressed(runtime_suppression) => {
            if record_miss_counters {
                record_runtime_suppressed_prepared_static_activation_miss(machine, execution_mode, instruction_address, runtime_suppression);
            }
        }
        GbaMachineArm7tdmiPreparedStaticLookupMiss::ExecutionBlockMissing => {
            if machine.has_shared_static_arm7tdmi_prepared_image() {
                machine.record_prepared_static_execution_block_missing_until_suppressed(instruction_address, execution_mode);
            }
            if record_miss_counters {
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_lookup(0);
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_activation_miss(
                        GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::ExecutionBlockMissing,
                        execution_mode,
                        instruction_address,
                    );
            }
        }
        GbaMachineArm7tdmiPreparedStaticLookupMiss::NonStaticAddress => {
            if record_miss_counters {
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_lookup(0);
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_activation_miss(
                        GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::NonStaticAddress,
                        execution_mode,
                        instruction_address,
                    );
            }
        }
        GbaMachineArm7tdmiPreparedStaticLookupMiss::PreparedEntryEmpty => {
            if record_miss_counters {
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_lookup(0);
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_activation_miss(
                        GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::PreparedEntryEmpty,
                        execution_mode,
                        instruction_address,
                    );
            }
        }
    }
}

fn prepared_static_runtime_suppression_for_lookup(
    machine: &GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
) -> GbaMachineArm7tdmiPreparedStaticRuntimeSuppression {
    if lookup_recording.records_runtime_suppressed_miss() {
        return machine.prepared_static_runtime_suppression_for_execution_address(instruction_address, execution_mode);
    }
    if machine.prepared_static_runtime_is_suppressed_for_execution_address(instruction_address, execution_mode) {
        return GbaMachineArm7tdmiPreparedStaticRuntimeSuppression::suppressed_without_source();
    }
    GbaMachineArm7tdmiPreparedStaticRuntimeSuppression::default()
}

fn record_runtime_suppressed_prepared_static_lookup_miss(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
    runtime_suppression: GbaMachineArm7tdmiPreparedStaticRuntimeSuppression,
    miss_source: GbaMachineArm7tdmiPreparedStaticLookupMissSource,
) {
    if lookup_recording.records_runtime_suppressed_miss() {
        record_prepared_static_lookup_miss(
            machine,
            instruction_address,
            execution_mode,
            lookup_recording,
            GbaMachineArm7tdmiPreparedStaticLookupMiss::RuntimeSuppressed(runtime_suppression),
            miss_source,
        );
    }
}

pub(super) fn arm7tdmi_instruction_execution_source_for_current_execution(
    machine: &mut GbaMachine
) -> Result<GbaMachineArm7tdmiInstructionExecutionSource, DolrusError> {
    let standard_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
    if !machine.has_static_arm7tdmi_execution_blocks() {
        let Some(active_block_tail_cursor) = machine.active_or_activated_arm7tdmi_block_tail_cursor_for_standard_execution_source(standard_execution_source)?
        else {
            return Ok(GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source));
        };

        return Ok(active_block_tail_execution_source_from_cursor(active_block_tail_cursor));
    }
    if let Some(prepared_source) = cached_prepared_static_instruction_execution_source_for_standard_execution_source(
        machine,
        standard_execution_source,
        GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordMissOnly,
    ) {
        return Ok(prepared_source.after_current_execution_guard());
    }
    if standard_execution_source.execution_mode() == ArmExecutionMode::Arm {
        if let Some(prepared_source) = prepared_static_instruction_execution_source_for_address_and_mode(
            machine,
            standard_execution_source.instruction_address(),
            standard_execution_source.execution_mode(),
            GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordMissOnly,
        ) {
            return Ok(prepared_source.after_current_execution_guard());
        }

        let Some(active_block_tail_cursor) = machine.active_or_activated_arm7tdmi_block_tail_cursor_for_standard_execution_source(standard_execution_source)?
        else {
            return Ok(GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source));
        };

        return Ok(active_block_tail_execution_source_from_cursor(active_block_tail_cursor));
    }

    let (silent_prepared_source, silent_prepared_miss) = silent_prepared_static_instruction_execution_source_for_address_and_mode_with_miss(
        machine,
        standard_execution_source.instruction_address(),
        standard_execution_source.execution_mode(),
    );
    if let Some(prepared_source) = silent_prepared_source {
        return Ok(prepared_source.after_current_execution_guard());
    }

    if let Some(active_block_tail_cursor) = machine.active_or_activated_arm7tdmi_block_tail_cursor_for_standard_execution_source(standard_execution_source)? {
        return Ok(active_block_tail_execution_source_from_cursor(active_block_tail_cursor));
    }

    if let Some(silent_prepared_miss) = silent_prepared_miss {
        record_prepared_static_lookup_miss(
            machine,
            standard_execution_source.instruction_address(),
            standard_execution_source.execution_mode(),
            GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordMissOnly,
            silent_prepared_miss,
            GbaMachineArm7tdmiPreparedStaticLookupMissSource::CurrentSourceReplay,
        );
    }

    Ok(GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source))
}

#[cfg(test)]
pub(super) fn prepared_static_instruction_execution_source_for_current_execution_without_recording_lookup(
    machine: &mut GbaMachine
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    prepared_static_instruction_execution_source_for_current_execution_with_recording(machine, GbaMachineArm7tdmiPreparedStaticLookupRecording::Silent)
}

pub(super) fn prepared_static_instruction_execution_source_after_instruction_or_carried_cursor(
    machine: &mut GbaMachine,
    instruction_step: &GbaMachineArm7tdmiInstructionStep,
    carried_active_block_tail_cursor: Option<GbaMachineArm7tdmiActiveBlockTailCursor>,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    if !machine.has_static_arm7tdmi_execution_blocks() {
        return Ok(None);
    }
    if let Some(carried_active_block_tail_cursor) = carried_active_block_tail_cursor {
        return Ok(prepared_static_instruction_execution_source_for_active_tail_cursor(
            machine,
            carried_active_block_tail_cursor,
            lookup_recording,
        ));
    }
    if !instruction_step.writes_program_counter() {
        let next_instruction_address = instruction_step
            .instruction_address()
            .wrapping_add(instruction_step.execution_mode().instruction_width_bytes());
        if !instruction_address_can_have_static_prepared_entry(next_instruction_address) {
            if lookup_recording.records_non_static_miss() {
                record_prepared_static_lookup_miss(
                    machine,
                    next_instruction_address,
                    instruction_step.execution_mode(),
                    lookup_recording,
                    GbaMachineArm7tdmiPreparedStaticLookupMiss::NonStaticAddress,
                    GbaMachineArm7tdmiPreparedStaticLookupMissSource::AfterInstruction,
                );
            }
            return Ok(None);
        }
        if let Some(prepared_source) = cached_prepared_static_instruction_execution_source_for_address_and_mode(
            machine,
            next_instruction_address,
            instruction_step.execution_mode(),
            lookup_recording,
        ) {
            return Ok(Some(prepared_source.after_current_execution_guard()));
        }
        if let Some(poll_tail_source) =
            prepared_static_direct_memory_poll_tail_source_after_sequential_instruction(machine, instruction_step, next_instruction_address)
        {
            record_prepared_static_lookup_hit_for_diagnostics(machine, lookup_recording, 1);
            return Ok(Some(
                GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(poll_tail_source).after_current_execution_guard(),
            ));
        }
        if lookup_recording.is_silent() {
            return Ok(silent_prepared_static_instruction_execution_source_for_address_and_mode_when_entries_exist(
                machine,
                next_instruction_address,
                instruction_step.execution_mode(),
            )
            .map(GbaMachineArm7tdmiInstructionExecutionSource::after_current_execution_guard));
        }
        return Ok(prepared_static_instruction_execution_source_for_address_and_mode(
            machine,
            next_instruction_address,
            instruction_step.execution_mode(),
            lookup_recording,
        )
        .map(GbaMachineArm7tdmiInstructionExecutionSource::after_current_execution_guard));
    }

    prepared_static_instruction_execution_source_for_current_execution_with_recording(machine, lookup_recording)
}

fn prepared_static_direct_memory_poll_tail_source_after_sequential_instruction(
    machine: &mut GbaMachine,
    instruction_step: &GbaMachineArm7tdmiInstructionStep,
    next_instruction_address: u32,
) -> Option<GbaMachineArm7tdmiPreparedStaticDirectMemoryPollTailSource> {
    if instruction_step.execution_mode() != ArmExecutionMode::Thumb {
        return None;
    }
    let poll_tail_source =
        prepared_static_direct_memory_poll_tail_source_for_execution_address(machine, next_instruction_address, instruction_step.execution_mode())?;
    let head_instruction_address = poll_tail_source.head_source().instruction_address();
    let executed_instruction_address = instruction_step.instruction_address();
    (executed_instruction_address == head_instruction_address || executed_instruction_address == head_instruction_address.wrapping_add(2))
        .then_some(poll_tail_source)
}

fn prepared_static_instruction_execution_source_for_current_execution_with_recording(
    machine: &mut GbaMachine,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
) -> Result<Option<GbaMachineArm7tdmiInstructionExecutionSource>, DolrusError> {
    let standard_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
    if !machine.has_static_arm7tdmi_execution_blocks() {
        return Ok(None);
    }
    let instruction_address = standard_execution_source.instruction_address();
    let execution_mode = standard_execution_source.execution_mode();
    if !instruction_address_can_have_static_prepared_entry(instruction_address) {
        if lookup_recording.records_non_static_miss() {
            record_prepared_static_lookup_miss(
                machine,
                instruction_address,
                execution_mode,
                lookup_recording,
                GbaMachineArm7tdmiPreparedStaticLookupMiss::NonStaticAddress,
                GbaMachineArm7tdmiPreparedStaticLookupMissSource::CurrentExecution,
            );
        }
        return Ok(None);
    }
    if let Some(prepared_source) =
        cached_prepared_static_instruction_execution_source_for_standard_execution_source(machine, standard_execution_source, lookup_recording)
    {
        return Ok(Some(prepared_source.after_current_execution_guard()));
    }
    Ok(prepared_static_instruction_execution_source_for_address_and_mode(
        machine,
        instruction_address,
        execution_mode,
        lookup_recording,
    ))
    .map(|prepared_source| prepared_source.map(GbaMachineArm7tdmiInstructionExecutionSource::after_current_execution_guard))
}

pub(super) fn prepared_static_or_standard_instruction_execution_source_for_current_execution(
    machine: &mut GbaMachine
) -> Result<GbaMachineArm7tdmiInstructionExecutionSource, DolrusError> {
    let standard_execution_source = machine.standard_arm7tdmi_execution_source_for_current_execution()?;
    Ok(prepared_static_or_standard_instruction_execution_source_for_standard_execution_source(
        machine,
        standard_execution_source,
    ))
}

pub(super) fn prepared_static_or_standard_instruction_execution_source_for_standard_execution_source(
    machine: &mut GbaMachine,
    standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
) -> GbaMachineArm7tdmiInstructionExecutionSource {
    if let Some(prepared_source) = cached_prepared_static_instruction_execution_source_for_standard_execution_source(
        machine,
        standard_execution_source,
        GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordMissOnly,
    ) {
        return prepared_source;
    }

    let instruction_address = standard_execution_source.instruction_address();
    let execution_mode = standard_execution_source.execution_mode();
    if !instruction_address_can_have_static_prepared_entry(instruction_address) {
        return GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source);
    }

    if machine.prepared_static_runtime_is_suppressed_for_execution_address(instruction_address, execution_mode) {
        if let Some(poll_tail_source) = prepared_static_direct_memory_poll_tail_source_for_execution_address(machine, instruction_address, execution_mode) {
            return GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(poll_tail_source);
        }
        return GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source);
    }

    let execution_block_handle = machine.execution_block_handle_for_execution_address(instruction_address, execution_mode);
    prepared_static_instruction_execution_source_for_static_address_and_execution_block_handle(
        machine,
        instruction_address,
        execution_mode,
        execution_block_handle,
        GbaMachineArm7tdmiPreparedStaticLookupRecording::RecordMissOnly,
        GbaMachineArm7tdmiPreparedStaticLookupMissSource::AddressMode,
    )
    .unwrap_or(GbaMachineArm7tdmiInstructionExecutionSource::StandardWithPosition(standard_execution_source))
}

pub(super) fn prepared_static_instruction_execution_source_for_active_tail_cursor(
    machine: &mut GbaMachine,
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    if !machine.has_static_arm7tdmi_execution_blocks() {
        return None;
    }
    let instruction_address = active_block_tail_cursor.instruction_address();
    let execution_mode = active_block_tail_cursor.execution_mode();

    if let Some(prepared_source) = prepared_static_direct_memory_poll_tail_source_for_active_tail_cursor(machine, &active_block_tail_cursor, lookup_recording) {
        record_prepared_static_lookup_hit_for_diagnostics(
            machine,
            lookup_recording,
            prepared_static_lookup_hit_op_count_for_instruction_source(prepared_source),
        );
        return Some(prepared_source.after_current_execution_guard());
    }

    if let Some(prepared_static_source) = cached_prepared_static_block_entry_source_for_address_and_mode(
        machine,
        instruction_address,
        execution_mode,
        GbaMachineArm7tdmiPreparedStaticLookupRecording::Silent,
    ) {
        if prepared_static_source.execution_block_handle() == active_block_tail_cursor.execution_block_handle() {
            record_prepared_static_lookup_hit_for_diagnostics(machine, lookup_recording, prepared_static_source.op_count());
            return Some(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_static_source).after_current_execution_guard());
        }
    }

    if let Some(prepared_source) = silent_prepared_static_instruction_execution_source_for_active_tail_cursor_handle(machine, &active_block_tail_cursor) {
        record_prepared_static_lookup_hit_for_diagnostics(
            machine,
            lookup_recording,
            prepared_static_lookup_hit_op_count_for_instruction_source(prepared_source),
        );
        return Some(prepared_source.after_current_execution_guard());
    }

    let indexed_execution_block_handle = machine.execution_block_handle_for_execution_address(instruction_address, execution_mode);
    if indexed_execution_block_handle.is_dummy() || indexed_execution_block_handle != active_block_tail_cursor.execution_block_handle() {
        return prepared_static_instruction_execution_source_for_static_address_and_execution_block_handle(
            machine,
            instruction_address,
            execution_mode,
            indexed_execution_block_handle,
            lookup_recording,
            GbaMachineArm7tdmiPreparedStaticLookupMissSource::ActiveTailIndexed,
        );
    }

    prepared_static_instruction_execution_source_for_address_mode_and_known_execution_block_handle(
        machine,
        instruction_address,
        execution_mode,
        active_block_tail_cursor.execution_block_handle(),
        lookup_recording,
    )
}

fn prepared_static_direct_memory_poll_tail_source_for_active_tail_cursor(
    machine: &mut GbaMachine,
    active_block_tail_cursor: &GbaMachineArm7tdmiActiveBlockTailCursor,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    if active_block_tail_cursor.execution_mode() != ArmExecutionMode::Thumb || active_block_tail_cursor.execution_block_handle().is_dummy() {
        return None;
    }
    let (poll_tail_source, compare_tail_miss_reason, terminal_tail_miss_reason) =
        prepared_static_direct_memory_poll_tail_source_for_execution_address_with_miss_reasons(
            machine,
            active_block_tail_cursor.instruction_address(),
            active_block_tail_cursor.execution_mode(),
        );
    let Some(poll_tail_source) = poll_tail_source else {
        if lookup_recording.records_miss()
            && let Some(compare_tail_miss_reason) = compare_tail_miss_reason
        {
            machine
                .arm7tdmi_performance_counters
                .record_prepared_direct_memory_poll_tail_lookup_miss_reason(compare_tail_miss_reason);
            if let Some(terminal_tail_miss_reason) = terminal_tail_miss_reason {
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_direct_memory_poll_tail_lookup_miss_reason(terminal_tail_miss_reason);
            }
        }
        return None;
    };
    let prepared_source = GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(poll_tail_source);
    prepared_static_instruction_execution_source_matches_active_tail_cursor(prepared_source, active_block_tail_cursor).then_some(prepared_source)
}

fn silent_prepared_static_instruction_execution_source_for_active_tail_cursor_handle(
    machine: &mut GbaMachine,
    active_block_tail_cursor: &GbaMachineArm7tdmiActiveBlockTailCursor,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    let prepared_source = prepared_static_instruction_execution_source_for_address_mode_and_known_execution_block_handle(
        machine,
        active_block_tail_cursor.instruction_address(),
        active_block_tail_cursor.execution_mode(),
        active_block_tail_cursor.execution_block_handle(),
        GbaMachineArm7tdmiPreparedStaticLookupRecording::Silent,
    )?;
    prepared_static_instruction_execution_source_matches_active_tail_cursor(prepared_source, active_block_tail_cursor).then_some(prepared_source)
}

fn prepared_static_lookup_hit_op_count_for_instruction_source(prepared_instruction_source: GbaMachineArm7tdmiInstructionExecutionSource) -> u16 {
    match prepared_instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_static_source)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntryAfterCurrentExecutionGuard(prepared_static_source) => {
            prepared_static_source.op_count()
        }
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(_)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(_) => 1,
        _ => 0,
    }
}

pub(super) fn prepared_static_instruction_execution_source_matches_active_tail_cursor(
    prepared_instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
    active_block_tail_cursor: &GbaMachineArm7tdmiActiveBlockTailCursor,
) -> bool {
    match prepared_instruction_source {
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_static_source)
        | GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntryAfterCurrentExecutionGuard(prepared_static_source) => {
            prepared_static_source.instruction_address() == active_block_tail_cursor.instruction_address()
                && prepared_static_source.execution_mode() == active_block_tail_cursor.execution_mode()
                && prepared_static_source.execution_block_handle() == active_block_tail_cursor.execution_block_handle()
        }
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(poll_tail_source) => {
            poll_tail_source.instruction_address() == active_block_tail_cursor.instruction_address()
                && poll_tail_source.execution_mode() == active_block_tail_cursor.execution_mode()
        }
        GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTailAfterCurrentExecutionGuard(poll_tail_source) => {
            poll_tail_source.instruction_address() == active_block_tail_cursor.instruction_address()
                && poll_tail_source.execution_mode() == active_block_tail_cursor.execution_mode()
        }
        _ => false,
    }
}

pub(super) fn cache_prepared_static_instruction_execution_source(
    machine: &mut GbaMachine,
    instruction_source: GbaMachineArm7tdmiInstructionExecutionSource,
) {
    let Some(prepared_static_source) = instruction_source.prepared_static_block_entry_source() else {
        return;
    };
    *machine.arm7tdmi_cached_prepared_static_source = prepared_static_source;
}

fn cached_prepared_static_instruction_execution_source_for_standard_execution_source(
    machine: &mut GbaMachine,
    standard_execution_source: GbaMachineArm7tdmiStandardExecutionSource,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    cached_prepared_static_instruction_execution_source_for_address_and_mode(
        machine,
        standard_execution_source.instruction_address(),
        standard_execution_source.execution_mode(),
        lookup_recording,
    )
}

fn cached_prepared_static_block_entry_source_for_address_and_mode(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
) -> Option<GbaMachineArm7tdmiPreparedStaticBlockEntrySource> {
    let prepared_static_source = *machine.arm7tdmi_cached_prepared_static_source;
    if prepared_static_source.is_dummy() {
        return None;
    }
    if prepared_static_source.instruction_address() != instruction_address || prepared_static_source.execution_mode() != execution_mode {
        return None;
    }
    if machine.prepared_static_runtime_is_suppressed_for_execution_address(instruction_address, execution_mode) {
        machine.clear_cached_arm7tdmi_prepared_static_source();
        return None;
    }

    let entry_member = prepared_static_source.entry_member();
    if prepared_static_source.execution_block_handle().is_dummy()
        || entry_member.is_dummy()
        || entry_member.execution_block_handle() != prepared_static_source.execution_block_handle()
    {
        machine.clear_cached_arm7tdmi_prepared_static_source();
        return None;
    }

    record_prepared_static_lookup_hit_for_diagnostics(machine, lookup_recording, prepared_static_source.op_count());
    Some(prepared_static_source)
}

fn cached_prepared_static_source_covers_non_entry_address(
    machine: &GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> bool {
    let prepared_static_source = *machine.arm7tdmi_cached_prepared_static_source;
    if prepared_static_source.is_dummy()
        || prepared_static_source.execution_mode() != execution_mode
        || instruction_address <= prepared_static_source.instruction_address()
    {
        return false;
    }
    let Some(source_byte_count) = u32::from(prepared_static_source.op_count()).checked_mul(execution_mode.instruction_width_bytes()) else {
        return false;
    };
    let Some(source_end_address) = prepared_static_source
        .instruction_address()
        .checked_add(source_byte_count)
    else {
        return false;
    };
    instruction_address < source_end_address
}

fn suppress_unprofitable_prepared_static_scalar_source(
    machine: &mut GbaMachine,
    prepared_static_source: GbaMachineArm7tdmiPreparedStaticBlockEntrySource,
) -> GbaMachineArm7tdmiPreparedRuntimeSuppressionSource {
    let suppression_source = GbaMachineArm7tdmiPreparedRuntimeSuppressionSource::new(
        GbaMachineArm7tdmiPreparedRuntimeSuppressionReason::PreparedBackendDeclined,
        prepared_static_source.entry_member().entry_class(),
    );
    machine.record_prepared_static_entry_runtime_reject_until_suppressed_for_source_with_suppression_source(prepared_static_source, suppression_source);
    suppression_source
}

pub(super) fn cached_prepared_static_instruction_execution_source_for_address_and_mode(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    cached_prepared_static_block_entry_source_for_address_and_mode(machine, instruction_address, execution_mode, lookup_recording)
        .map(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry)
}

pub(super) fn prepared_static_instruction_execution_source_for_address_and_mode(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    if lookup_recording.is_silent() && !machine.has_static_arm7tdmi_prepared_entries() {
        return None;
    }
    if !instruction_address_can_have_static_prepared_entry(instruction_address) {
        if lookup_recording.records_non_static_miss() {
            record_prepared_static_lookup_miss(
                machine,
                instruction_address,
                execution_mode,
                lookup_recording,
                GbaMachineArm7tdmiPreparedStaticLookupMiss::NonStaticAddress,
                GbaMachineArm7tdmiPreparedStaticLookupMissSource::AddressMode,
            );
        }
        return None;
    }
    let runtime_suppression = prepared_static_runtime_suppression_for_lookup(machine, instruction_address, execution_mode, lookup_recording);
    if runtime_suppression.is_suppressed() {
        if let Some(poll_tail_source) = prepared_static_direct_memory_poll_tail_source_for_execution_address(machine, instruction_address, execution_mode) {
            record_prepared_static_lookup_hit_for_diagnostics(machine, lookup_recording, 1);
            return Some(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(
                poll_tail_source,
            ));
        }
        record_runtime_suppressed_prepared_static_lookup_miss(
            machine,
            instruction_address,
            execution_mode,
            lookup_recording,
            runtime_suppression,
            GbaMachineArm7tdmiPreparedStaticLookupMissSource::AddressMode,
        );
        return None;
    }

    let execution_block_handle = machine.execution_block_handle_for_execution_address(instruction_address, execution_mode);
    prepared_static_instruction_execution_source_for_static_address_and_execution_block_handle(
        machine,
        instruction_address,
        execution_mode,
        execution_block_handle,
        lookup_recording,
        GbaMachineArm7tdmiPreparedStaticLookupMissSource::AddressMode,
    )
}

pub(super) fn silent_prepared_static_instruction_execution_source_for_address_and_mode_when_entries_exist(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    silent_prepared_static_instruction_execution_source_for_address_and_mode_with_miss(machine, instruction_address, execution_mode).0
}

fn silent_prepared_static_instruction_execution_source_for_address_and_mode_with_miss(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> (
    Option<GbaMachineArm7tdmiInstructionExecutionSource>,
    Option<GbaMachineArm7tdmiPreparedStaticLookupMiss>,
) {
    if !machine.has_static_arm7tdmi_execution_blocks() {
        return (None, None);
    }
    if !instruction_address_can_have_static_prepared_entry(instruction_address) {
        return (None, Some(GbaMachineArm7tdmiPreparedStaticLookupMiss::NonStaticAddress));
    }
    let runtime_suppression = prepared_static_runtime_suppression_for_lookup(
        machine,
        instruction_address,
        execution_mode,
        GbaMachineArm7tdmiPreparedStaticLookupRecording::Silent,
    );
    if runtime_suppression.is_suppressed() {
        if let Some(poll_tail_source) = prepared_static_direct_memory_poll_tail_source_for_execution_address(machine, instruction_address, execution_mode) {
            return (
                Some(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(
                    poll_tail_source,
                )),
                None,
            );
        }
        return (None, Some(GbaMachineArm7tdmiPreparedStaticLookupMiss::RuntimeSuppressed(runtime_suppression)));
    }

    let execution_block_handle = machine.execution_block_handle_for_execution_address(instruction_address, execution_mode);
    if execution_block_handle.is_dummy() {
        return (None, Some(GbaMachineArm7tdmiPreparedStaticLookupMiss::ExecutionBlockMissing));
    }
    if let Some(prepared_static_source) =
        machine.static_prepared_execution_block_entry_source_for_execution_block_handle(instruction_address, execution_mode, execution_block_handle)
    {
        if prepared_static_source_is_scalar_sized_singleton(prepared_static_source) {
            suppress_unprofitable_prepared_static_scalar_source(machine, prepared_static_source);
            let runtime_suppression = machine.prepared_static_runtime_suppression_for_execution_address(instruction_address, execution_mode);
            return (None, Some(GbaMachineArm7tdmiPreparedStaticLookupMiss::RuntimeSuppressed(runtime_suppression)));
        }
        *machine.arm7tdmi_cached_prepared_static_source = prepared_static_source;
        return (
            Some(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_static_source)),
            None,
        );
    }
    (None, Some(GbaMachineArm7tdmiPreparedStaticLookupMiss::PreparedEntryEmpty))
}

pub(super) fn prepared_static_instruction_execution_source_for_address_mode_and_known_execution_block_handle(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    execution_block_handle: ArenaHandle,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    if lookup_recording.is_silent() && !machine.has_static_arm7tdmi_prepared_entries() {
        return None;
    }
    if !instruction_address_can_have_static_prepared_entry(instruction_address) {
        if lookup_recording.records_non_static_miss() {
            record_prepared_static_lookup_miss(
                machine,
                instruction_address,
                execution_mode,
                lookup_recording,
                GbaMachineArm7tdmiPreparedStaticLookupMiss::NonStaticAddress,
                GbaMachineArm7tdmiPreparedStaticLookupMissSource::KnownHandle,
            );
        }
        return None;
    }
    let runtime_suppression = prepared_static_runtime_suppression_for_lookup(machine, instruction_address, execution_mode, lookup_recording);
    if runtime_suppression.is_suppressed() {
        if let Some(poll_tail_source) = prepared_static_direct_memory_poll_tail_source_for_execution_address(machine, instruction_address, execution_mode) {
            record_prepared_static_lookup_hit_for_diagnostics(machine, lookup_recording, 1);
            return Some(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticDirectMemoryPollTail(
                poll_tail_source,
            ));
        }
        record_runtime_suppressed_prepared_static_lookup_miss(
            machine,
            instruction_address,
            execution_mode,
            lookup_recording,
            runtime_suppression,
            GbaMachineArm7tdmiPreparedStaticLookupMissSource::KnownHandle,
        );
        return None;
    }

    prepared_static_instruction_execution_source_for_static_address_and_execution_block_handle(
        machine,
        instruction_address,
        execution_mode,
        execution_block_handle,
        lookup_recording,
        GbaMachineArm7tdmiPreparedStaticLookupMissSource::KnownHandle,
    )
}

fn prepared_static_instruction_execution_source_for_static_address_and_execution_block_handle(
    machine: &mut GbaMachine,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    execution_block_handle: ArenaHandle,
    lookup_recording: GbaMachineArm7tdmiPreparedStaticLookupRecording,
    miss_source: GbaMachineArm7tdmiPreparedStaticLookupMissSource,
) -> Option<GbaMachineArm7tdmiInstructionExecutionSource> {
    if execution_block_handle.is_dummy() {
        if cached_prepared_static_source_covers_non_entry_address(machine, instruction_address, execution_mode) {
            return None;
        }
        record_prepared_static_lookup_miss(
            machine,
            instruction_address,
            execution_mode,
            lookup_recording,
            GbaMachineArm7tdmiPreparedStaticLookupMiss::ExecutionBlockMissing,
            miss_source,
        );
        return None;
    }
    if let Some(prepared_static_source) =
        machine.static_prepared_execution_block_entry_source_for_execution_block_handle(instruction_address, execution_mode, execution_block_handle)
    {
        let entry_member = prepared_static_source.entry_member();
        let prepared_entry_op_count = entry_member.op_count();
        if lookup_recording.records_miss() && prepared_static_source_is_scalar_sized_singleton(prepared_static_source) {
            let suppression_source = suppress_unprofitable_prepared_static_scalar_source(machine, prepared_static_source);
            if lookup_recording.records_runtime_suppressed_miss() && machine.arm7tdmi_performance_counters.enabled() {
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_lookup(0);
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_activation_miss(
                        GbaMachineArm7tdmiPreparedEffectBlockActivationMissReason::RuntimeSuppressed,
                        execution_mode,
                        instruction_address,
                    );
                machine
                    .arm7tdmi_performance_counters
                    .record_prepared_effect_block_entry_runtime_suppression_source(suppression_source, execution_mode, instruction_address);
            }
            return None;
        }
        *machine.arm7tdmi_cached_prepared_static_source = prepared_static_source;
        record_prepared_static_lookup_hit_for_diagnostics(machine, lookup_recording, prepared_entry_op_count);
        return Some(GbaMachineArm7tdmiInstructionExecutionSource::PreparedStaticBlockEntry(prepared_static_source));
    }
    record_prepared_static_lookup_miss(
        machine,
        instruction_address,
        execution_mode,
        lookup_recording,
        GbaMachineArm7tdmiPreparedStaticLookupMiss::PreparedEntryEmpty,
        miss_source,
    );
    None
}

const fn instruction_address_can_have_static_prepared_entry(instruction_address: u32) -> bool {
    matches!(instruction_address >> 24, 0x08 | 0x09)
}

pub(super) fn active_block_tail_execution_source_from_cursor(
    active_block_tail_cursor: GbaMachineArm7tdmiActiveBlockTailCursor
) -> GbaMachineArm7tdmiInstructionExecutionSource {
    let runtime_safe_tail_op_count = active_block_tail_cursor.remaining_runtime_safe_op_count();
    if runtime_safe_tail_op_count != 0 {
        return GbaMachineArm7tdmiInstructionExecutionSource::RuntimeSafeActiveBlockTail {
            cursor: active_block_tail_cursor,
            remaining_op_count: runtime_safe_tail_op_count,
        };
    }

    GbaMachineArm7tdmiInstructionExecutionSource::TrustedActiveBlockTail(active_block_tail_cursor)
}
