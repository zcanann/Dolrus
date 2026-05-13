use crate::{
    EffectGraphDependencyRange, EffectGraphDependencyRecord, EffectGraphExecutableEffectBlockHandle, EffectGraphExecutableEffectBlockRecord,
    EffectGraphExecutableSpanRecord, EffectGraphExecutionSnapshot, EffectGraphSummaryBundleIndexes, EffectGraphSummaryHandle, EffectGraphSummaryLookupRecord,
    EffectGraphSummaryRecord, EffectInstructionSet,
};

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
            .executable_effect_blocks_storage()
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
            .lookup_records_storage()
            .binary_search_by_key(&(instruction_set, entry_address), |lookup_record| {
                (lookup_record.instruction_set(), lookup_record.entry_address())
            })
            .ok()?;

        Some(self.indexes.lookup_records_storage()[lookup_index].summary_handle())
    }

    pub fn summary_handle_containing_address(
        &self,
        address: u64,
        instruction_set: EffectInstructionSet,
    ) -> Option<EffectGraphSummaryHandle> {
        let lookup_index = self
            .indexes
            .lookup_records_storage()
            .partition_point(|lookup_record| (lookup_record.instruction_set(), lookup_record.entry_address()) <= (instruction_set, address))
            .checked_sub(1)?;
        let lookup_record = self.indexes.lookup_records_storage()[lookup_index];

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
