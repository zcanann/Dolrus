use crate::{EffectGraphExecutionSnapshot, EffectGraphRegionIndex};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphDependencyRange {
    start: u32,
    len: u32,
}

impl EffectGraphDependencyRange {
    pub const fn new(
        start: u32,
        len: u32,
    ) -> Self {
        Self { start, len }
    }

    pub const fn start(self) -> u32 {
        self.start
    }

    pub const fn len(self) -> u32 {
        self.len
    }

    pub const fn is_empty(self) -> bool {
        self.len == 0
    }

    pub const fn end(self) -> u32 {
        self.start.saturating_add(self.len)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphDependencyRecord {
    region_index: EffectGraphRegionIndex,
    start_offset: u32,
    byte_count: u32,
    observed_generation: u64,
}

impl EffectGraphDependencyRecord {
    pub const fn new(
        region_index: EffectGraphRegionIndex,
        start_offset: u32,
        byte_count: u32,
        observed_generation: u64,
    ) -> Self {
        Self {
            region_index,
            start_offset,
            byte_count,
            observed_generation,
        }
    }

    pub const fn region_index(self) -> EffectGraphRegionIndex {
        self.region_index
    }

    pub const fn start_offset(self) -> u32 {
        self.start_offset
    }

    pub const fn byte_count(self) -> u32 {
        self.byte_count
    }

    pub const fn observed_generation(self) -> u64 {
        self.observed_generation
    }

    pub fn is_poisoned(
        self,
        snapshot: &EffectGraphExecutionSnapshot<'_>,
    ) -> bool {
        let Some(region) = snapshot.region(self.region_index) else {
            return true;
        };

        region.generation() != self.observed_generation || u64::from(self.start_offset).saturating_add(u64::from(self.byte_count)) > region.byte_count()
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        EffectGraphDependencyRecord, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphExecutionSnapshot,
        EffectGraphNormalizedRegion, EffectGraphRegionIndex,
    };

    #[test]
    fn dependency_poison_tracks_region_generation() {
        let bytes = [0; 16];
        let clean_snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x1000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Mutable,
            7,
        )]);
        let poisoned_snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x1000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Mutable,
            8,
        )]);
        let dependency = EffectGraphDependencyRecord::new(EffectGraphRegionIndex::new(0), 4, 4, 7);

        assert!(!dependency.is_poisoned(&clean_snapshot));
        assert!(dependency.is_poisoned(&poisoned_snapshot));
    }
}
