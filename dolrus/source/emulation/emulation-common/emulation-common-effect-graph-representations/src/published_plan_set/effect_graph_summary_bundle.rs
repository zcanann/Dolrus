use crate::{
    EffectGraphDependencyRange, EffectGraphDependencyRecord, EffectGraphExecutableEffectBlockHandle, EffectGraphExecutableEffectBlockRecord,
    EffectGraphExecutableSpanRecord, EffectGraphExecutionSnapshot, EffectGraphMemoryEffectPattern, EffectGraphSummaryHandle, EffectGraphSummaryLookupRecord,
    EffectGraphSummaryRecord, EffectInstructionSet,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphSummaryBundleIndexes {
    lookup_records: Vec<EffectGraphSummaryLookupRecord>,
    executable_spans: Vec<EffectGraphExecutableSpanRecord>,
    executable_effect_blocks: Vec<EffectGraphExecutableEffectBlockRecord>,
}

impl EffectGraphSummaryBundleIndexes {
    pub fn from_summaries(summaries: &[EffectGraphSummaryRecord]) -> Self {
        let lookup_records = build_lookup_records(&summaries);
        let (executable_spans, executable_effect_blocks) = build_executable_spans(&summaries);

        Self {
            lookup_records,
            executable_spans,
            executable_effect_blocks,
        }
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
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphSummaryBundle {
    generation: u64,
    summaries: Vec<EffectGraphSummaryRecord>,
    dependencies: Vec<EffectGraphDependencyRecord>,
    indexes: EffectGraphSummaryBundleIndexes,
}

impl EffectGraphSummaryBundle {
    pub fn new(
        generation: u64,
        summaries: Vec<EffectGraphSummaryRecord>,
        dependencies: Vec<EffectGraphDependencyRecord>,
    ) -> Self {
        let indexes = EffectGraphSummaryBundleIndexes::from_summaries(&summaries);

        Self::from_indexes(generation, summaries, dependencies, indexes)
    }

    pub const fn from_indexes(
        generation: u64,
        summaries: Vec<EffectGraphSummaryRecord>,
        dependencies: Vec<EffectGraphDependencyRecord>,
        indexes: EffectGraphSummaryBundleIndexes,
    ) -> Self {
        Self {
            generation,
            summaries,
            dependencies,
            indexes,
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

    pub const fn indexes(&self) -> &EffectGraphSummaryBundleIndexes {
        &self.indexes
    }

    pub fn lookup_records(&self) -> &[EffectGraphSummaryLookupRecord] {
        self.indexes.lookup_records()
    }

    pub fn executable_spans(&self) -> &[EffectGraphExecutableSpanRecord] {
        self.indexes.executable_spans()
    }

    pub fn executable_effect_blocks(&self) -> &[EffectGraphExecutableEffectBlockRecord] {
        self.indexes.executable_effect_blocks()
    }

    pub fn executable_effect_block(
        &self,
        handle: EffectGraphExecutableEffectBlockHandle,
    ) -> Option<EffectGraphExecutableEffectBlockRecord> {
        self.indexes
            .executable_effect_blocks
            .get(handle.as_usize())
            .copied()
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
            .indexes
            .lookup_records
            .binary_search_by_key(&(instruction_set, entry_address), |lookup_record| {
                (lookup_record.instruction_set(), lookup_record.entry_address())
            })
            .ok()?;

        Some(self.indexes.lookup_records[lookup_index].summary_handle())
    }

    pub fn summary_handle_containing_address(
        &self,
        address: u64,
        instruction_set: EffectInstructionSet,
    ) -> Option<EffectGraphSummaryHandle> {
        let lookup_index = self
            .indexes
            .lookup_records
            .partition_point(|lookup_record| (lookup_record.instruction_set(), lookup_record.entry_address()) <= (instruction_set, address))
            .checked_sub(1)?;
        let lookup_record = self.indexes.lookup_records[lookup_index];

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

fn build_lookup_records(summaries: &[EffectGraphSummaryRecord]) -> Vec<EffectGraphSummaryLookupRecord> {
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
    lookup_records
}

fn build_executable_spans(summaries: &[EffectGraphSummaryRecord]) -> (Vec<EffectGraphExecutableSpanRecord>, Vec<EffectGraphExecutableEffectBlockRecord>) {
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

    (executable_spans, executable_effect_blocks)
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
