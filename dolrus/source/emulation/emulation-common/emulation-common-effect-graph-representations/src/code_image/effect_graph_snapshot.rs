use crate::{EffectGraphExecutableRegion, EffectGraphRegionIndex};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectGraphExecutionSnapshot<'bytes> {
    executable_regions: Vec<EffectGraphExecutableRegion<'bytes>>,
}

impl<'bytes> EffectGraphExecutionSnapshot<'bytes> {
    pub fn new(mut executable_regions: Vec<EffectGraphExecutableRegion<'bytes>>) -> Self {
        executable_regions.sort_by_key(|region| region.base_address());
        executable_regions.retain(|region| region.byte_count() > 0);
        Self { executable_regions }
    }

    pub fn executable_regions(&self) -> &[EffectGraphExecutableRegion<'bytes>] {
        &self.executable_regions
    }

    pub fn region(
        &self,
        region_index: EffectGraphRegionIndex,
    ) -> Option<EffectGraphExecutableRegion<'bytes>> {
        self.executable_regions.get(region_index.as_usize()).copied()
    }

    pub fn region_containing_address(
        &self,
        address: u64,
    ) -> Option<(EffectGraphRegionIndex, EffectGraphExecutableRegion<'bytes>)> {
        let region_index = self
            .executable_regions
            .binary_search_by(|region| {
                if region.end_address_exclusive() <= address {
                    std::cmp::Ordering::Less
                } else if region.base_address() > address {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .ok()?;

        Some((EffectGraphRegionIndex::new(region_index as u32), self.executable_regions[region_index]))
    }

    pub fn read_bytes(
        &self,
        address: u64,
        byte_count: usize,
    ) -> Option<&'bytes [u8]> {
        let (_region_index, region) = self.region_containing_address(address)?;
        region.read_bytes(address, byte_count)
    }
}

#[cfg(test)]
mod tests {
    use crate::{EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphExecutionSnapshot, EffectGraphNormalizedRegion};

    #[test]
    fn snapshot_sorts_regions_and_reads_by_address() {
        let high_bytes = [7, 8, 9];
        let low_bytes = [1, 2, 3, 4];
        let snapshot = EffectGraphExecutionSnapshot::new(vec![
            EffectGraphExecutableRegion::new(
                EffectGraphNormalizedRegion::new(0x2000, high_bytes.len() as u64),
                &high_bytes,
                EffectGraphExecutableRegionMutability::Immutable,
                0,
            ),
            EffectGraphExecutableRegion::new(
                EffectGraphNormalizedRegion::new(0x1000, low_bytes.len() as u64),
                &low_bytes,
                EffectGraphExecutableRegionMutability::Immutable,
                0,
            ),
        ]);

        assert_eq!(snapshot.executable_regions()[0].base_address(), 0x1000);
        assert_eq!(snapshot.read_bytes(0x1001, 2), Some(&low_bytes[1..3]));
        assert_eq!(snapshot.read_bytes(0x2000, 3), Some(&high_bytes[..]));
        assert_eq!(snapshot.read_bytes(0x1003, 2), None);
    }
}
