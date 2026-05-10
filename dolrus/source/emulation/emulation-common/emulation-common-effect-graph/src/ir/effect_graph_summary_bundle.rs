use crate::{
    EffectGraphBuildReport, EffectGraphDependencyRange, EffectGraphDependencyRecord, EffectGraphExecutionSnapshot, EffectGraphMemoryEffectKind,
    EffectGraphMemoryEffectLayout, EffectGraphMemoryEffectPattern, EffectGraphRegionIndex, EffectInstructionSet,
};
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EffectGraphSummaryHandle(u32);

impl EffectGraphSummaryHandle {
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    pub const fn as_usize(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EffectGraphExecutableEffectBlockHandle(u32);

impl EffectGraphExecutableEffectBlockHandle {
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    pub const fn as_usize(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectGraphSummaryLookupRecord {
    entry_address: u64,
    end_address_exclusive: u64,
    instruction_set: EffectInstructionSet,
    summary_handle: EffectGraphSummaryHandle,
}

impl EffectGraphSummaryLookupRecord {
    const fn new(
        entry_address: u64,
        end_address_exclusive: u64,
        instruction_set: EffectInstructionSet,
        summary_handle: EffectGraphSummaryHandle,
    ) -> Self {
        Self {
            entry_address,
            end_address_exclusive,
            instruction_set,
            summary_handle,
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

    pub const fn summary_handle(self) -> EffectGraphSummaryHandle {
        self.summary_handle
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphSummaryStatus {
    #[default]
    Unknown,
    Valid,
    Poisoned,
}

impl EffectGraphSummaryStatus {
    pub const fn is_valid(self) -> bool {
        matches!(self, Self::Valid)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectGraphSummaryRecord {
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
    is_straight_line_optimizable_candidate: bool,
    generation: u64,
    status: EffectGraphSummaryStatus,
    dependency_range: EffectGraphDependencyRange,
}

impl EffectGraphSummaryRecord {
    pub const fn new(
        entry_address: u64,
        end_address_exclusive: u64,
        instruction_set: EffectInstructionSet,
        instruction_count: u32,
        has_memory_effect: bool,
        first_memory_effect_address: Option<u64>,
        is_straight_line_optimizable_candidate: bool,
        generation: u64,
        status: EffectGraphSummaryStatus,
        dependency_range: EffectGraphDependencyRange,
    ) -> Self {
        Self::new_with_memory_effect_kind_mask(
            entry_address,
            end_address_exclusive,
            instruction_set,
            instruction_count,
            if has_memory_effect { instruction_count } else { 0 },
            has_memory_effect,
            if has_memory_effect {
                EffectGraphMemoryEffectKind::BlockReadWrite.effect_mask()
            } else {
                0
            },
            0,
            if has_memory_effect {
                EffectGraphMemoryEffectPattern::GenericMemoryEffect
            } else {
                EffectGraphMemoryEffectPattern::None
            },
            EffectGraphMemoryEffectLayout::none(),
            first_memory_effect_address,
            is_straight_line_optimizable_candidate,
            generation,
            status,
            dependency_range,
        )
    }

    pub const fn new_with_memory_effect_kind_mask(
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
        first_memory_effect_address: Option<u64>,
        is_straight_line_optimizable_candidate: bool,
        generation: u64,
        status: EffectGraphSummaryStatus,
        dependency_range: EffectGraphDependencyRange,
    ) -> Self {
        Self {
            entry_address,
            end_address_exclusive,
            instruction_set,
            instruction_count,
            memory_effect_instruction_count,
            has_memory_effect,
            memory_effect_kind_mask,
            memory_effect_register_mask,
            memory_effect_pattern,
            memory_effect_layout,
            first_memory_effect_address_plus_one: pack_optional_address(first_memory_effect_address),
            is_straight_line_optimizable_candidate,
            generation,
            status,
            dependency_range,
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

    pub const fn is_straight_line_optimizable_candidate(self) -> bool {
        self.is_straight_line_optimizable_candidate
    }

    pub const fn executable_span_lowering_class(self) -> Option<EffectGraphExecutableSpanLoweringClass> {
        if !self.is_straight_line_optimizable_candidate {
            None
        } else if self.has_block_memory_effect() {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineBlockMemoryEffect)
        } else if self.has_read_memory_effect() && self.has_write_memory_effect() {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadWriteEffect)
        } else if self.has_write_memory_effect() {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryWriteEffect)
        } else if self.has_read_memory_effect() {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadEffect)
        } else if self.has_memory_effect {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryEffect)
        } else {
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineRegisterOnly)
        }
    }

    pub const fn generation(self) -> u64 {
        self.generation
    }

    pub const fn status(self) -> EffectGraphSummaryStatus {
        self.status
    }

    pub const fn dependency_range(self) -> EffectGraphDependencyRange {
        self.dependency_range
    }

    pub const fn with_dependency_range(
        mut self,
        dependency_range: EffectGraphDependencyRange,
    ) -> Self {
        self.dependency_range = dependency_range;
        self
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectGraphExecutableSpanEntryKind {
    SummaryEntry,
    FirstMemoryEffect,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectGraphExecutableSpanLoweringClass {
    StraightLineRegisterOnly,
    StraightLineMemoryEffect,
    StraightLineMemoryReadEffect,
    StraightLineMemoryWriteEffect,
    StraightLineMemoryReadWriteEffect,
    StraightLineBlockMemoryEffect,
    FirstMemoryEffectTail,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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
    const fn from_span(span: EffectGraphExecutableSpanRecord) -> Self {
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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
    const fn from_summary(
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

    fn from_summary_first_memory_effect(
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

    const fn with_executable_effect_block_handle(
        mut self,
        handle: EffectGraphExecutableEffectBlockHandle,
    ) -> Self {
        self.executable_effect_block_handle_plus_one = handle.0.saturating_add(1);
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

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphSummaryBundle {
    generation: u64,
    summaries: Vec<EffectGraphSummaryRecord>,
    dependencies: Vec<EffectGraphDependencyRecord>,
    lookup_records: Vec<EffectGraphSummaryLookupRecord>,
    executable_spans: Vec<EffectGraphExecutableSpanRecord>,
    executable_effect_blocks: Vec<EffectGraphExecutableEffectBlockRecord>,
}

impl EffectGraphSummaryBundle {
    pub fn new(
        generation: u64,
        summaries: Vec<EffectGraphSummaryRecord>,
        dependencies: Vec<EffectGraphDependencyRecord>,
    ) -> Self {
        let mut lookup_records = Vec::with_capacity(summaries.len());
        for (summary_index, summary) in summaries.iter().enumerate() {
            lookup_records.push(EffectGraphSummaryLookupRecord::new(
                summary.entry_address(),
                summary.end_address_exclusive(),
                summary.instruction_set(),
                EffectGraphSummaryHandle::new(summary_index as u32),
            ));
        }
        lookup_records.sort_by_key(|lookup_record| (lookup_record.instruction_set(), lookup_record.entry_address()));
        let mut executable_spans = Vec::with_capacity(summaries.len().saturating_mul(2));
        let mut executable_effect_blocks = Vec::new();
        for (summary_index, summary) in summaries.iter().copied().enumerate() {
            if !summary.is_straight_line_optimizable_candidate() {
                continue;
            }

            let summary_handle = EffectGraphSummaryHandle::new(summary_index as u32);
            let mut entry_span = EffectGraphExecutableSpanRecord::from_summary(summary_handle, summary);
            if let Some(effect_block_handle) = append_executable_effect_block_for_span(&mut executable_effect_blocks, entry_span) {
                entry_span = entry_span.with_executable_effect_block_handle(effect_block_handle);
            }
            executable_spans.push(entry_span);
            if let Some(memory_tail_span) = EffectGraphExecutableSpanRecord::from_summary_first_memory_effect(summary_handle, summary) {
                let mut memory_tail_span = memory_tail_span;
                if let Some(effect_block_handle) = append_executable_effect_block_for_span(&mut executable_effect_blocks, memory_tail_span) {
                    memory_tail_span = memory_tail_span.with_executable_effect_block_handle(effect_block_handle);
                }
                executable_spans.push(memory_tail_span);
            }
        }

        Self {
            generation,
            summaries,
            dependencies,
            lookup_records,
            executable_spans,
            executable_effect_blocks,
        }
    }

    pub const fn generation(&self) -> u64 {
        self.generation
    }

    pub fn summaries(&self) -> &[EffectGraphSummaryRecord] {
        &self.summaries
    }

    pub fn dependencies(&self) -> &[EffectGraphDependencyRecord] {
        &self.dependencies
    }

    pub fn lookup_records(&self) -> &[EffectGraphSummaryLookupRecord] {
        &self.lookup_records
    }

    pub fn executable_spans(&self) -> &[EffectGraphExecutableSpanRecord] {
        &self.executable_spans
    }

    pub fn executable_effect_blocks(&self) -> &[EffectGraphExecutableEffectBlockRecord] {
        &self.executable_effect_blocks
    }

    pub fn executable_effect_block(
        &self,
        handle: EffectGraphExecutableEffectBlockHandle,
    ) -> Option<EffectGraphExecutableEffectBlockRecord> {
        self.executable_effect_blocks.get(handle.as_usize()).copied()
    }

    pub fn summary(
        &self,
        handle: EffectGraphSummaryHandle,
    ) -> Option<EffectGraphSummaryRecord> {
        self.summaries.get(handle.as_usize()).copied()
    }

    pub fn summary_handle_for_entry(
        &self,
        entry_address: u64,
        instruction_set: EffectInstructionSet,
    ) -> Option<EffectGraphSummaryHandle> {
        let lookup_index = self
            .lookup_records
            .binary_search_by_key(&(instruction_set, entry_address), |lookup_record| {
                (lookup_record.instruction_set(), lookup_record.entry_address())
            })
            .ok()?;

        Some(self.lookup_records[lookup_index].summary_handle())
    }

    pub fn summary_handle_containing_address(
        &self,
        address: u64,
        instruction_set: EffectInstructionSet,
    ) -> Option<EffectGraphSummaryHandle> {
        let lookup_index = self
            .lookup_records
            .partition_point(|lookup_record| (lookup_record.instruction_set(), lookup_record.entry_address()) <= (instruction_set, address))
            .checked_sub(1)?;
        let lookup_record = self.lookup_records[lookup_index];

        (lookup_record.instruction_set() == instruction_set && address >= lookup_record.entry_address() && address < lookup_record.end_address_exclusive())
            .then_some(lookup_record.summary_handle())
    }

    pub fn summary_is_usable_for_entry(
        &self,
        entry_address: u64,
        instruction_set: EffectInstructionSet,
        snapshot: &EffectGraphExecutionSnapshot<'_>,
    ) -> bool {
        self.summary_handle_for_entry(entry_address, instruction_set)
            .is_some_and(|summary_handle| self.summary_is_usable(summary_handle, snapshot))
    }

    pub fn summary_is_usable_containing_address(
        &self,
        address: u64,
        instruction_set: EffectInstructionSet,
        snapshot: &EffectGraphExecutionSnapshot<'_>,
    ) -> bool {
        self.summary_handle_containing_address(address, instruction_set)
            .is_some_and(|summary_handle| self.summary_is_usable(summary_handle, snapshot))
    }

    pub fn summary_is_usable(
        &self,
        handle: EffectGraphSummaryHandle,
        snapshot: &EffectGraphExecutionSnapshot<'_>,
    ) -> bool {
        let Some(summary) = self.summary(handle) else {
            return false;
        };
        if !summary.status().is_valid() {
            return false;
        }

        self.dependencies_for_range(summary.dependency_range())
            .is_some_and(|dependencies| {
                dependencies
                    .iter()
                    .all(|dependency| !dependency.is_poisoned(snapshot))
            })
    }

    pub fn dependencies_for_range(
        &self,
        dependency_range: EffectGraphDependencyRange,
    ) -> Option<&[EffectGraphDependencyRecord]> {
        let start = dependency_range.start() as usize;
        let end = dependency_range.end() as usize;
        self.dependencies.get(start..end)
    }
}

#[derive(Debug, Default)]
struct EffectGraphSummaryBuildOutput {
    summaries: Vec<EffectGraphSummaryRecord>,
    dependencies: Vec<EffectGraphDependencyRecord>,
}

impl EffectGraphSummaryBuildOutput {
    fn append(
        &mut self,
        mut other: Self,
    ) {
        let dependency_offset = self.dependencies.len() as u32;
        self.summaries.extend(other.summaries.drain(..).map(|summary| {
            let dependency_range = summary.dependency_range();
            summary.with_dependency_range(EffectGraphDependencyRange::new(
                dependency_range.start().saturating_add(dependency_offset),
                dependency_range.len(),
            ))
        }));
        self.dependencies.append(&mut other.dependencies);
    }
}

fn append_executable_effect_block_for_span(
    executable_effect_blocks: &mut Vec<EffectGraphExecutableEffectBlockRecord>,
    span: EffectGraphExecutableSpanRecord,
) -> Option<EffectGraphExecutableEffectBlockHandle> {
    if !span_can_have_executable_effect_block(span) {
        return None;
    }

    let handle = EffectGraphExecutableEffectBlockHandle::new(u32::try_from(executable_effect_blocks.len()).ok()?);
    executable_effect_blocks.push(EffectGraphExecutableEffectBlockRecord::from_span(span));
    Some(handle)
}

fn span_can_have_executable_effect_block(span: EffectGraphExecutableSpanRecord) -> bool {
    if span.first_memory_effect_address() != Some(span.entry_address()) {
        return false;
    }

    matches!(
        span.memory_effect_pattern(),
        EffectGraphMemoryEffectPattern::FillCandidate
            | EffectGraphMemoryEffectPattern::TableInitCandidate
            | EffectGraphMemoryEffectPattern::CopyCandidate
            | EffectGraphMemoryEffectPattern::BlockMemoryCandidate
    )
}

const fn effect_instruction_width_bytes(instruction_set: EffectInstructionSet) -> Option<u64> {
    match instruction_set.id() {
        1 => Some(4),
        2 => Some(2),
        3 => Some(4),
        _ => None,
    }
}

const fn pack_optional_address(address: Option<u64>) -> u64 {
    match address {
        Some(address) => address.wrapping_add(1),
        None => 0,
    }
}

const fn unpack_optional_address(address_plus_one: u64) -> Option<u64> {
    if address_plus_one == 0 {
        None
    } else {
        Some(address_plus_one.wrapping_sub(1))
    }
}

pub fn build_effect_graph_summary_bundle_from_blocks(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    build_report: &EffectGraphBuildReport,
    instruction_set: EffectInstructionSet,
    generation: u64,
) -> EffectGraphSummaryBundle {
    let mut summaries = Vec::with_capacity(build_report.blocks().len());
    let mut dependencies = Vec::with_capacity(build_report.blocks().len());
    let mut region_cursor = 0usize;

    for block in build_report.blocks() {
        while snapshot
            .executable_regions()
            .get(region_cursor)
            .is_some_and(|region| region.end_address_exclusive() <= block.start_address())
        {
            region_cursor = region_cursor.saturating_add(1);
        }

        let Some(region) = snapshot.executable_regions().get(region_cursor).copied() else {
            continue;
        };
        if block.start_address() < region.base_address() || block.end_address_exclusive() > region.end_address_exclusive() {
            continue;
        }

        let start_offset = block.start_address().saturating_sub(region.base_address());
        let byte_count = block
            .end_address_exclusive()
            .saturating_sub(block.start_address());
        if start_offset > u64::from(u32::MAX) || byte_count > u64::from(u32::MAX) {
            continue;
        }

        let region_index = EffectGraphRegionIndex::new(region_cursor as u32);
        let dependency_start = dependencies.len() as u32;
        dependencies.push(EffectGraphDependencyRecord::new(
            region_index,
            start_offset as u32,
            byte_count as u32,
            region.generation(),
        ));
        summaries.push(EffectGraphSummaryRecord::new_with_memory_effect_kind_mask(
            block.start_address(),
            block.end_address_exclusive(),
            instruction_set,
            block.instruction_count().min(u32::MAX as usize) as u32,
            block.memory_effect_instruction_count().min(u32::MAX as usize) as u32,
            block.has_memory_effect(),
            block.memory_effect_kind_mask(),
            block.memory_effect_register_mask(),
            block.memory_effect_pattern(),
            block.memory_effect_layout(),
            block.first_memory_effect_address(),
            block.is_straight_line_optimizable_candidate(),
            generation,
            EffectGraphSummaryStatus::Valid,
            EffectGraphDependencyRange::new(dependency_start, 1),
        ));
    }

    EffectGraphSummaryBundle::new(generation, summaries, dependencies)
}

pub fn build_effect_graph_summary_bundle_from_blocks_parallel(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    build_report: &EffectGraphBuildReport,
    instruction_set: EffectInstructionSet,
    generation: u64,
    target_blocks_per_range: usize,
    parallel_min_ranges: usize,
) -> EffectGraphSummaryBundle {
    let target_blocks_per_range = target_blocks_per_range.max(1);
    let blocks = build_report.blocks();
    if blocks.len() < target_blocks_per_range.saturating_mul(parallel_min_ranges.max(1)) {
        return build_effect_graph_summary_bundle_from_blocks(snapshot, build_report, instruction_set, generation);
    }

    let local_outputs: Vec<_> = blocks
        .par_chunks(target_blocks_per_range)
        .map(|block_range| collect_summary_build_output_from_blocks(snapshot, block_range, instruction_set, generation))
        .collect();
    let mut output = EffectGraphSummaryBuildOutput::default();
    for local_output in local_outputs {
        output.append(local_output);
    }

    EffectGraphSummaryBundle::new(generation, output.summaries, output.dependencies)
}

fn collect_summary_build_output_from_blocks(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    blocks: &[crate::EffectGraphBlock],
    instruction_set: EffectInstructionSet,
    generation: u64,
) -> EffectGraphSummaryBuildOutput {
    let mut output = EffectGraphSummaryBuildOutput {
        summaries: Vec::with_capacity(blocks.len()),
        dependencies: Vec::with_capacity(blocks.len()),
    };
    let mut region_cursor = 0usize;

    for block in blocks {
        while snapshot
            .executable_regions()
            .get(region_cursor)
            .is_some_and(|region| region.end_address_exclusive() <= block.start_address())
        {
            region_cursor = region_cursor.saturating_add(1);
        }

        let Some(region) = snapshot.executable_regions().get(region_cursor).copied() else {
            continue;
        };
        if block.start_address() < region.base_address() || block.end_address_exclusive() > region.end_address_exclusive() {
            continue;
        }

        let start_offset = block.start_address().saturating_sub(region.base_address());
        let byte_count = block
            .end_address_exclusive()
            .saturating_sub(block.start_address());
        if start_offset > u64::from(u32::MAX) || byte_count > u64::from(u32::MAX) {
            continue;
        }

        let region_index = EffectGraphRegionIndex::new(region_cursor as u32);
        let dependency_start = output.dependencies.len() as u32;
        output.dependencies.push(EffectGraphDependencyRecord::new(
            region_index,
            start_offset as u32,
            byte_count as u32,
            region.generation(),
        ));
        output
            .summaries
            .push(EffectGraphSummaryRecord::new_with_memory_effect_kind_mask(
                block.start_address(),
                block.end_address_exclusive(),
                instruction_set,
                block.instruction_count().min(u32::MAX as usize) as u32,
                block.memory_effect_instruction_count().min(u32::MAX as usize) as u32,
                block.has_memory_effect(),
                block.memory_effect_kind_mask(),
                block.memory_effect_register_mask(),
                block.memory_effect_pattern(),
                block.memory_effect_layout(),
                block.first_memory_effect_address(),
                block.is_straight_line_optimizable_candidate(),
                generation,
                EffectGraphSummaryStatus::Valid,
                EffectGraphDependencyRange::new(dependency_start, 1),
            ));
    }

    output
}

#[cfg(test)]
mod tests {
    use crate::{
        EffectGraphDependencyRange, EffectGraphDependencyRecord, EffectGraphEdge, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability,
        EffectGraphExecutableSpanEntryKind, EffectGraphExecutableSpanLoweringClass, EffectGraphExecutionSnapshot, EffectGraphInstructionClass,
        EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectGraphMemoryEffectKind, EffectGraphMemoryEffectPattern, EffectGraphMemoryOperandShape,
        EffectGraphNormalizedRegion, EffectGraphRegionIndex, EffectGraphSummaryBundle, EffectGraphSummaryHandle, EffectGraphSummaryRecord,
        EffectGraphSummaryStatus, EffectInstructionSet, build_effect_graph_audit, build_effect_graph_audit_with_seed_addresses,
        build_effect_graph_summary_bundle_from_blocks, build_effect_graph_summary_bundle_from_blocks_parallel,
    };

    #[test]
    fn summary_bundle_uses_arena_dependencies_for_poison_checks() {
        let bytes = [0; 32];
        let clean_snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            3,
        )]);
        let stale_snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            4,
        )]);
        let bundle = EffectGraphSummaryBundle::new(
            1,
            vec![EffectGraphSummaryRecord::new(
                0x0800_0000,
                0x0800_0008,
                EffectInstructionSet::ARM7TDMI_THUMB,
                4,
                false,
                None,
                true,
                1,
                EffectGraphSummaryStatus::Valid,
                EffectGraphDependencyRange::new(0, 1),
            )],
            vec![EffectGraphDependencyRecord::new(
                EffectGraphRegionIndex::new(0),
                0,
                8,
                3,
            )],
        );

        assert!(bundle.summary_is_usable(EffectGraphSummaryHandle::new(0), &clean_snapshot));
        assert!(!bundle.summary_is_usable(EffectGraphSummaryHandle::new(0), &stale_snapshot));
    }

    #[test]
    fn poisoned_summary_is_not_usable_even_when_dependencies_match() {
        let bytes = [0; 32];
        let snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            3,
        )]);
        let bundle = EffectGraphSummaryBundle::new(
            1,
            vec![EffectGraphSummaryRecord::new(
                0x0800_0000,
                0x0800_0008,
                EffectInstructionSet::ARM7TDMI_THUMB,
                4,
                false,
                None,
                true,
                1,
                EffectGraphSummaryStatus::Poisoned,
                EffectGraphDependencyRange::new(0, 0),
            )],
            Vec::new(),
        );

        assert!(!bundle.summary_is_usable(EffectGraphSummaryHandle::new(0), &snapshot));
    }

    #[test]
    fn summary_bundle_lookup_resolves_entry_and_instruction_set() {
        let bytes = [0; 16];
        let snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let build_report = build_effect_graph_audit(vec![
            instruction(0x0800_0000, Some(0x0800_0002), EffectGraphInstructionEdges::empty()),
            instruction(0x0800_0002, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);
        let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 1);

        assert_eq!(bundle.summaries().len(), 1);
        assert_eq!(bundle.dependencies().len(), 1);
        let summary = bundle.summaries()[0];
        assert_eq!(summary.instruction_count(), 2);
        assert!(!summary.has_memory_effect());
        assert!(summary.is_straight_line_optimizable_candidate());
        assert!(bundle.summary_is_usable_for_entry(0x0800_0000, EffectInstructionSet::ARM7TDMI_THUMB, &snapshot));
        assert!(bundle.summary_is_usable_containing_address(0x0800_0002, EffectInstructionSet::ARM7TDMI_THUMB, &snapshot));
        assert!(!bundle.summary_is_usable_containing_address(0x0800_0004, EffectInstructionSet::ARM7TDMI_THUMB, &snapshot));
        assert!(!bundle.summary_is_usable_for_entry(0x0800_0000, EffectInstructionSet::ARM7TDMI_ARM, &snapshot));
    }

    #[test]
    fn parallel_summary_bundle_matches_serial_bundle() {
        let instruction_count = 10usize;
        let bytes = vec![0; instruction_count.saturating_mul(2)];
        let snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            7,
        )]);
        let seed_addresses: Vec<_> = (0..instruction_count)
            .map(|instruction_index| 0x0800_0000 + instruction_index.saturating_mul(2) as u64)
            .collect();
        let instruction_facts: Vec<_> = seed_addresses
            .iter()
            .copied()
            .map(|address| instruction(address, Some(address + 2), EffectGraphInstructionEdges::empty()))
            .collect();
        let build_report = build_effect_graph_audit_with_seed_addresses(instruction_facts, &seed_addresses);

        let serial_bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 11);
        let parallel_bundle = build_effect_graph_summary_bundle_from_blocks_parallel(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 11, 4, 2);

        assert_eq!(parallel_bundle, serial_bundle);
    }

    #[test]
    fn summary_bundle_lowers_straight_line_candidates_to_executable_spans() {
        let bytes = [0; 16];
        let snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let build_report = build_effect_graph_audit(vec![
            EffectGraphInstructionFacts::new_with_edges(
                0x0800_0000,
                2,
                EffectInstructionSet::ARM7TDMI_THUMB,
                EffectGraphInstructionClass::MemoryRead,
                Some(0x0800_0002),
                EffectGraphInstructionEdges::empty(),
            ),
            instruction(0x0800_0002, Some(0x0800_0004), EffectGraphInstructionEdges::empty()),
            instruction(0x0800_0004, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 1);

        assert_eq!(bundle.executable_spans().len(), 1);
        let executable_span = bundle.executable_spans()[0];
        assert_eq!(executable_span.entry_address(), 0x0800_0000);
        assert_eq!(executable_span.entry_kind(), EffectGraphExecutableSpanEntryKind::SummaryEntry);
        assert_eq!(executable_span.end_address_exclusive(), 0x0800_0006);
        assert_eq!(executable_span.instruction_set(), EffectInstructionSet::ARM7TDMI_THUMB);
        assert_eq!(executable_span.instruction_count(), 3);
        assert!(executable_span.has_memory_effect());
        assert_eq!(executable_span.first_memory_effect_address(), Some(0x0800_0000));
        assert_eq!(executable_span.summary_handle(), EffectGraphSummaryHandle::new(0));
        assert_eq!(
            executable_span.lowering_class(),
            EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadEffect
        );
    }

    #[test]
    fn executable_spans_include_first_memory_effect_tail_entries() {
        let bytes = [0u8; 8];
        let snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let build_report = build_effect_graph_audit(vec![
            instruction(0x0800_0000, Some(0x0800_0002), EffectGraphInstructionEdges::empty()),
            EffectGraphInstructionFacts::new_with_edges(
                0x0800_0002,
                2,
                EffectInstructionSet::ARM7TDMI_THUMB,
                EffectGraphInstructionClass::MemoryRead,
                Some(0x0800_0004),
                EffectGraphInstructionEdges::empty(),
            ),
            instruction(0x0800_0004, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 1);

        assert_eq!(bundle.executable_spans().len(), 2);
        let entry_span = bundle.executable_spans()[0];
        assert_eq!(entry_span.entry_kind(), EffectGraphExecutableSpanEntryKind::SummaryEntry);
        assert_eq!(
            entry_span.lowering_class(),
            EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadEffect
        );
        assert_eq!(entry_span.entry_address(), 0x0800_0000);
        assert_eq!(entry_span.instruction_count(), 3);
        assert_eq!(entry_span.first_memory_effect_address(), Some(0x0800_0002));

        let memory_tail_span = bundle.executable_spans()[1];
        assert_eq!(memory_tail_span.entry_kind(), EffectGraphExecutableSpanEntryKind::FirstMemoryEffect);
        assert_eq!(memory_tail_span.lowering_class(), EffectGraphExecutableSpanLoweringClass::FirstMemoryEffectTail);
        assert_eq!(memory_tail_span.entry_address(), 0x0800_0002);
        assert_eq!(memory_tail_span.end_address_exclusive(), 0x0800_0006);
        assert_eq!(memory_tail_span.instruction_count(), 2);
        assert_eq!(memory_tail_span.summary_handle(), EffectGraphSummaryHandle::new(0));
    }

    #[test]
    fn register_only_summary_records_lower_to_register_only_span_class() {
        let summary = EffectGraphSummaryRecord::new(
            0x0800_0000,
            0x0800_0004,
            EffectInstructionSet::ARM7TDMI_THUMB,
            2,
            false,
            None,
            true,
            1,
            EffectGraphSummaryStatus::Valid,
            EffectGraphDependencyRange::new(0, 0),
        );

        assert_eq!(
            summary.executable_span_lowering_class(),
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineRegisterOnly)
        );
    }

    #[test]
    fn mixed_memory_summary_records_lower_to_read_write_span_class() {
        let bytes = [0u8; 8];
        let snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let build_report = build_effect_graph_audit(vec![
            EffectGraphInstructionFacts::new_with_edges(
                0x0800_0000,
                2,
                EffectInstructionSet::ARM7TDMI_THUMB,
                EffectGraphInstructionClass::MemoryRead,
                Some(0x0800_0002),
                EffectGraphInstructionEdges::empty(),
            ),
            EffectGraphInstructionFacts::new_with_edges(
                0x0800_0002,
                2,
                EffectInstructionSet::ARM7TDMI_THUMB,
                EffectGraphInstructionClass::MemoryWrite,
                None,
                EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge()),
            ),
        ]);

        let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 1);

        assert_eq!(
            bundle.executable_spans()[0].lowering_class(),
            EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadWriteEffect
        );
    }

    #[test]
    fn block_memory_summary_records_lower_to_block_span_class() {
        let bytes = [0u8; 8];
        let snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let build_report = build_effect_graph_audit(vec![
            EffectGraphInstructionFacts::new_with_memory_effect_and_edges(
                0x0800_0000,
                2,
                EffectInstructionSet::ARM7TDMI_THUMB,
                EffectGraphInstructionClass::BlockMemory,
                EffectGraphMemoryEffectKind::BlockWrite,
                Some(0x0800_0002),
                EffectGraphInstructionEdges::empty(),
            ),
            instruction(0x0800_0002, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 1);

        assert_eq!(
            bundle.executable_spans()[0].lowering_class(),
            EffectGraphExecutableSpanLoweringClass::StraightLineBlockMemoryEffect
        );
        assert!(bundle.executable_spans()[0].has_write_memory_effect());
        assert!(bundle.executable_spans()[0].has_block_memory_effect());
        assert_eq!(
            bundle.executable_spans()[0].memory_effect_pattern(),
            EffectGraphMemoryEffectPattern::BlockMemoryCandidate
        );
    }

    #[test]
    fn summary_bundle_carries_fill_candidate_pattern_to_executable_spans() {
        let bytes = [0u8; 8];
        let snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let build_report = build_effect_graph_audit(vec![
            store_with_immediate_offset(0x0800_0000, Some(0x0800_0002), 1, 2, 4, 0),
            store_with_immediate_offset(0x0800_0002, None, 1, 2, 4, 4),
        ]);

        let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 1);

        assert_eq!(bundle.summaries()[0].memory_effect_pattern(), EffectGraphMemoryEffectPattern::FillCandidate);
        assert_eq!(
            bundle.executable_spans()[0].memory_effect_pattern(),
            EffectGraphMemoryEffectPattern::FillCandidate
        );
    }

    #[test]
    fn summary_bundle_builds_handle_addressed_effect_blocks_for_fill_candidates() {
        let bytes = [0u8; 8];
        let snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let build_report = build_effect_graph_audit(vec![
            store_with_immediate_offset(0x0800_0000, Some(0x0800_0002), 1, 2, 4, 0),
            store_with_immediate_offset(0x0800_0002, None, 1, 2, 4, 4),
        ]);

        let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 1);

        assert_eq!(bundle.executable_effect_blocks().len(), 1);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("fill candidate effect block handle");
        let effect_block = bundle
            .executable_effect_block(effect_block_handle)
            .expect("fill candidate effect block");

        assert_eq!(effect_block.memory_effect_pattern(), EffectGraphMemoryEffectPattern::FillCandidate);
        assert_eq!(effect_block.required_register_invariant_mask(), (1u16 << 1) | (1u16 << 2));
        assert!(effect_block.memory_payload_is_dense());
        assert_eq!(effect_block.entry_address(), 0x0800_0000);
        assert_eq!(effect_block.end_address_exclusive(), 0x0800_0004);
        assert_eq!(effect_block.instruction_count(), 2);
        assert_eq!(effect_block.memory_effect_instruction_count(), 2);
        assert_eq!(effect_block.summary_handle(), EffectGraphSummaryHandle::new(0));
    }

    #[test]
    fn leading_register_setup_only_gives_the_memory_tail_an_effect_block_handle() {
        let bytes = [0u8; 8];
        let snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let build_report = build_effect_graph_audit(vec![
            instruction(0x0800_0000, Some(0x0800_0002), EffectGraphInstructionEdges::empty()),
            store_with_immediate_offset(0x0800_0002, Some(0x0800_0004), 1, 2, 4, 0),
            store_with_immediate_offset(0x0800_0004, None, 1, 2, 4, 4),
        ]);

        let bundle = build_effect_graph_summary_bundle_from_blocks(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 1);

        assert_eq!(bundle.executable_spans().len(), 2);
        assert_eq!(bundle.executable_effect_blocks().len(), 1);
        assert_eq!(bundle.executable_spans()[0].entry_kind(), EffectGraphExecutableSpanEntryKind::SummaryEntry);
        assert_eq!(bundle.executable_spans()[0].executable_effect_block_handle(), None);
        assert_eq!(bundle.executable_spans()[1].entry_kind(), EffectGraphExecutableSpanEntryKind::FirstMemoryEffect);

        let effect_block_handle = bundle.executable_spans()[1]
            .executable_effect_block_handle()
            .expect("memory tail effect block handle");
        let effect_block = bundle
            .executable_effect_block(effect_block_handle)
            .expect("memory tail effect block");

        assert_eq!(effect_block.entry_address(), 0x0800_0002);
        assert_eq!(effect_block.span_entry_kind(), EffectGraphExecutableSpanEntryKind::FirstMemoryEffect);
        assert_eq!(effect_block.memory_effect_pattern(), EffectGraphMemoryEffectPattern::FillCandidate);
        assert!(effect_block.memory_payload_is_dense());
    }

    fn instruction(
        address: u64,
        fallthrough_address: Option<u64>,
        edges: EffectGraphInstructionEdges,
    ) -> EffectGraphInstructionFacts {
        let class = if edges.as_slice().iter().any(|edge| edge.kind().is_terminal()) {
            EffectGraphInstructionClass::Return
        } else {
            EffectGraphInstructionClass::RegisterOnly
        };
        EffectGraphInstructionFacts::new_with_edges(address, 2, EffectInstructionSet::ARM7TDMI_THUMB, class, fallthrough_address, edges)
    }

    fn store_with_immediate_offset(
        address: u64,
        fallthrough_address: Option<u64>,
        base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        immediate_offset: u32,
    ) -> EffectGraphInstructionFacts {
        EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
            address,
            2,
            EffectInstructionSet::ARM7TDMI_THUMB,
            EffectGraphInstructionClass::MemoryWrite,
            EffectGraphMemoryEffectKind::Write,
            EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset),
            fallthrough_address,
            EffectGraphInstructionEdges::empty(),
        )
    }
}
