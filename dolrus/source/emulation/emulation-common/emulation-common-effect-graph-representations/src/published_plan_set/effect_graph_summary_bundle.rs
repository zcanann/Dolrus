use crate::{
    EffectGraphDependencyRange, EffectGraphDependencyRecord, EffectGraphExecutionSnapshot, EffectGraphMemoryEffectKind, EffectGraphMemoryEffectLayout,
    EffectGraphMemoryEffectPattern, EffectInstructionSet,
};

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
