use crate::{EffectGraphDependencyRange, EffectGraphDependencyRecord, EffectGraphExecutionSnapshot, EffectInstructionSet};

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
    instruction_set: EffectInstructionSet,
    generation: u64,
    status: EffectGraphSummaryStatus,
    dependency_range: EffectGraphDependencyRange,
}

impl EffectGraphSummaryRecord {
    pub const fn new(
        entry_address: u64,
        instruction_set: EffectInstructionSet,
        generation: u64,
        status: EffectGraphSummaryStatus,
        dependency_range: EffectGraphDependencyRange,
    ) -> Self {
        Self {
            entry_address,
            instruction_set,
            generation,
            status,
            dependency_range,
        }
    }

    pub const fn entry_address(self) -> u64 {
        self.entry_address
    }

    pub const fn instruction_set(self) -> EffectInstructionSet {
        self.instruction_set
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
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphSummaryBundle {
    generation: u64,
    summaries: Vec<EffectGraphSummaryRecord>,
    dependencies: Vec<EffectGraphDependencyRecord>,
}

impl EffectGraphSummaryBundle {
    pub fn new(
        generation: u64,
        summaries: Vec<EffectGraphSummaryRecord>,
        dependencies: Vec<EffectGraphDependencyRecord>,
    ) -> Self {
        Self {
            generation,
            summaries,
            dependencies,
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

    pub fn summary(
        &self,
        handle: EffectGraphSummaryHandle,
    ) -> Option<EffectGraphSummaryRecord> {
        self.summaries.get(handle.as_usize()).copied()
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

#[cfg(test)]
mod tests {
    use crate::{
        EffectGraphDependencyRange, EffectGraphDependencyRecord, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability,
        EffectGraphExecutionSnapshot, EffectGraphNormalizedRegion, EffectGraphRegionIndex, EffectGraphSummaryBundle, EffectGraphSummaryHandle,
        EffectGraphSummaryRecord, EffectGraphSummaryStatus, EffectInstructionSet,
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
                EffectInstructionSet::ARM7TDMI_THUMB,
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
                EffectInstructionSet::ARM7TDMI_THUMB,
                1,
                EffectGraphSummaryStatus::Poisoned,
                EffectGraphDependencyRange::new(0, 0),
            )],
            Vec::new(),
        );

        assert!(!bundle.summary_is_usable(EffectGraphSummaryHandle::new(0), &snapshot));
    }
}
