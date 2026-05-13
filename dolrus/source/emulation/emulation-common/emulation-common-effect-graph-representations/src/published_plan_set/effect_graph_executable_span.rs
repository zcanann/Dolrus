use crate::{
    EffectGraphExecutableEffectBlockHandle, EffectGraphMemoryEffectKind, EffectGraphMemoryEffectLayout, EffectGraphMemoryEffectPattern,
    EffectGraphSummaryHandle, EffectGraphSummaryRecord, EffectInstructionSet,
};

use super::effect_graph_packed_address::{pack_optional_address, unpack_optional_address};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphExecutableSpanEntryKind {
    #[default]
    SummaryEntry,
    FirstMemoryEffect,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphExecutableSpanLoweringClass {
    #[default]
    StraightLineRegisterOnly,
    StraightLineMemoryEffect,
    StraightLineMemoryReadEffect,
    StraightLineMemoryWriteEffect,
    StraightLineMemoryReadWriteEffect,
    StraightLineBlockMemoryEffect,
    FirstMemoryEffectTail,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphExecutableEffectBlockRecord {
    summary_handle: EffectGraphSummaryHandle,
    span_entry_kind: EffectGraphExecutableSpanEntryKind,
    memory_effect_pattern: EffectGraphMemoryEffectPattern,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    required_register_invariant_mask: u16,
    entry_address: u64,
    end_address_exclusive: u64,
    instruction_set: EffectInstructionSet,
    instruction_count: u32,
    memory_effect_instruction_count: u32,
}

impl EffectGraphExecutableEffectBlockRecord {
    pub(crate) const fn from_span(span: EffectGraphExecutableSpanRecord) -> Self {
        Self {
            summary_handle: span.summary_handle(),
            span_entry_kind: span.entry_kind(),
            memory_effect_pattern: span.memory_effect_pattern(),
            memory_effect_layout: span.memory_effect_layout(),
            required_register_invariant_mask: span.memory_effect_register_mask(),
            entry_address: span.entry_address(),
            end_address_exclusive: span.end_address_exclusive(),
            instruction_set: span.instruction_set(),
            instruction_count: span.instruction_count(),
            memory_effect_instruction_count: span.memory_effect_instruction_count(),
        }
    }

    pub const fn summary_handle(self) -> EffectGraphSummaryHandle {
        self.summary_handle
    }

    pub const fn span_entry_kind(self) -> EffectGraphExecutableSpanEntryKind {
        self.span_entry_kind
    }

    pub const fn memory_effect_pattern(self) -> EffectGraphMemoryEffectPattern {
        self.memory_effect_pattern
    }

    pub const fn memory_effect_layout(self) -> EffectGraphMemoryEffectLayout {
        self.memory_effect_layout
    }

    pub const fn required_register_invariant_mask(self) -> u16 {
        self.required_register_invariant_mask
    }

    pub const fn entry_address(self) -> u64 {
        self.entry_address
    }

    pub const fn end_address_exclusive(self) -> u64 {
        self.end_address_exclusive
    }

    pub const fn instruction_set(self) -> EffectInstructionSet {
        self.instruction_set
    }

    pub const fn instruction_count(self) -> u32 {
        self.instruction_count
    }

    pub const fn memory_effect_instruction_count(self) -> u32 {
        self.memory_effect_instruction_count
    }

    pub const fn memory_payload_is_dense(self) -> bool {
        self.instruction_count == self.memory_effect_instruction_count
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphExecutableSpanRecord {
    summary_handle: EffectGraphSummaryHandle,
    entry_kind: EffectGraphExecutableSpanEntryKind,
    lowering_class: EffectGraphExecutableSpanLoweringClass,
    executable_effect_block_handle_plus_one: u32,
    entry_address: u64,
    end_address_exclusive: u64,
    instruction_set: EffectInstructionSet,
    instruction_count: u32,
    memory_effect_instruction_count: u32,
    has_memory_effect: bool,
    memory_effect_kind_mask: u8,
    memory_effect_register_mask: u16,
    memory_effect_pattern: EffectGraphMemoryEffectPattern,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    first_memory_effect_address_plus_one: u64,
}

impl EffectGraphExecutableSpanRecord {
    pub(crate) const fn from_summary(
        summary_handle: EffectGraphSummaryHandle,
        summary: EffectGraphSummaryRecord,
    ) -> Self {
        Self {
            summary_handle,
            entry_kind: EffectGraphExecutableSpanEntryKind::SummaryEntry,
            lowering_class: match summary.executable_span_lowering_class() {
                Some(lowering_class) => lowering_class,
                None => EffectGraphExecutableSpanLoweringClass::StraightLineRegisterOnly,
            },
            executable_effect_block_handle_plus_one: 0,
            entry_address: summary.entry_address(),
            end_address_exclusive: summary.end_address_exclusive(),
            instruction_set: summary.instruction_set(),
            instruction_count: summary.instruction_count(),
            memory_effect_instruction_count: summary.memory_effect_instruction_count(),
            has_memory_effect: summary.has_memory_effect(),
            memory_effect_kind_mask: summary.memory_effect_kind_mask(),
            memory_effect_register_mask: summary.memory_effect_register_mask(),
            memory_effect_pattern: summary.memory_effect_pattern(),
            memory_effect_layout: summary.memory_effect_layout(),
            first_memory_effect_address_plus_one: pack_optional_address(summary.first_memory_effect_address()),
        }
    }

    pub(crate) fn from_summary_first_memory_effect(
        summary_handle: EffectGraphSummaryHandle,
        summary: EffectGraphSummaryRecord,
    ) -> Option<Self> {
        let first_memory_effect_address = summary.first_memory_effect_address()?;
        if first_memory_effect_address == summary.entry_address() {
            return None;
        }

        let instruction_width_bytes = effect_instruction_width_bytes(summary.instruction_set())?;
        let byte_count = summary
            .end_address_exclusive()
            .checked_sub(first_memory_effect_address)?;
        let instruction_count = u32::try_from(byte_count / instruction_width_bytes)
            .ok()
            .filter(|instruction_count| *instruction_count != 0)?;

        Some(Self {
            summary_handle,
            entry_kind: EffectGraphExecutableSpanEntryKind::FirstMemoryEffect,
            lowering_class: EffectGraphExecutableSpanLoweringClass::FirstMemoryEffectTail,
            executable_effect_block_handle_plus_one: 0,
            entry_address: first_memory_effect_address,
            end_address_exclusive: summary.end_address_exclusive(),
            instruction_set: summary.instruction_set(),
            instruction_count,
            memory_effect_instruction_count: summary.memory_effect_instruction_count().min(instruction_count),
            has_memory_effect: summary.has_memory_effect(),
            memory_effect_kind_mask: summary.memory_effect_kind_mask(),
            memory_effect_register_mask: summary.memory_effect_register_mask(),
            memory_effect_pattern: summary.memory_effect_pattern(),
            memory_effect_layout: summary.memory_effect_layout(),
            first_memory_effect_address_plus_one: pack_optional_address(Some(first_memory_effect_address)),
        })
    }

    pub(crate) const fn with_executable_effect_block_handle(
        mut self,
        handle: EffectGraphExecutableEffectBlockHandle,
    ) -> Self {
        self.executable_effect_block_handle_plus_one = handle.plus_one();
        self
    }

    pub const fn summary_handle(self) -> EffectGraphSummaryHandle {
        self.summary_handle
    }

    pub const fn entry_kind(self) -> EffectGraphExecutableSpanEntryKind {
        self.entry_kind
    }

    pub const fn lowering_class(self) -> EffectGraphExecutableSpanLoweringClass {
        self.lowering_class
    }

    pub const fn executable_effect_block_handle(self) -> Option<EffectGraphExecutableEffectBlockHandle> {
        if self.executable_effect_block_handle_plus_one == 0 {
            None
        } else {
            Some(EffectGraphExecutableEffectBlockHandle::new(self.executable_effect_block_handle_plus_one - 1))
        }
    }

    pub const fn entry_address(self) -> u64 {
        self.entry_address
    }

    pub const fn end_address_exclusive(self) -> u64 {
        self.end_address_exclusive
    }

    pub const fn instruction_set(self) -> EffectInstructionSet {
        self.instruction_set
    }

    pub const fn instruction_count(self) -> u32 {
        self.instruction_count
    }

    pub const fn memory_effect_instruction_count(self) -> u32 {
        self.memory_effect_instruction_count
    }

    pub const fn has_memory_effect(self) -> bool {
        self.has_memory_effect
    }

    pub const fn memory_effect_kind_mask(self) -> u8 {
        self.memory_effect_kind_mask
    }

    pub const fn memory_effect_register_mask(self) -> u16 {
        self.memory_effect_register_mask
    }

    pub const fn memory_effect_pattern(self) -> EffectGraphMemoryEffectPattern {
        self.memory_effect_pattern
    }

    pub const fn memory_effect_layout(self) -> EffectGraphMemoryEffectLayout {
        self.memory_effect_layout
    }

    pub const fn has_read_memory_effect(self) -> bool {
        self.memory_effect_kind_mask & EffectGraphMemoryEffectKind::read_mask() != 0
    }

    pub const fn has_write_memory_effect(self) -> bool {
        self.memory_effect_kind_mask & EffectGraphMemoryEffectKind::write_mask() != 0
    }

    pub const fn has_block_memory_effect(self) -> bool {
        self.memory_effect_kind_mask & EffectGraphMemoryEffectKind::block_mask() != 0
    }

    pub const fn first_memory_effect_address(self) -> Option<u64> {
        unpack_optional_address(self.first_memory_effect_address_plus_one)
    }
}

const fn effect_instruction_width_bytes(instruction_set: EffectInstructionSet) -> Option<u64> {
    match instruction_set.id() {
        1 => Some(4),
        2 => Some(2),
        3 => Some(4),
        _ => None,
    }
}
