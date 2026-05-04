#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EffectGraphRegionIndex(u32);

impl EffectGraphRegionIndex {
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    pub const fn get(self) -> u32 {
        self.0
    }

    pub const fn as_usize(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EffectGraphNormalizedRegion {
    base_address: u64,
    byte_count: u64,
}

impl EffectGraphNormalizedRegion {
    pub const fn new(
        base_address: u64,
        byte_count: u64,
    ) -> Self {
        Self { base_address, byte_count }
    }

    pub const fn base_address(self) -> u64 {
        self.base_address
    }

    pub const fn byte_count(self) -> u64 {
        self.byte_count
    }

    pub const fn end_address_exclusive(self) -> u64 {
        self.base_address.saturating_add(self.byte_count)
    }

    pub const fn is_empty(self) -> bool {
        self.byte_count == 0
    }

    pub const fn contains_address(
        self,
        address: u64,
    ) -> bool {
        address >= self.base_address && address < self.end_address_exclusive()
    }

    pub const fn contains_range(
        self,
        address: u64,
        byte_count: u64,
    ) -> bool {
        address >= self.base_address && address.saturating_add(byte_count) <= self.end_address_exclusive()
    }

    pub const fn offset_for_address(
        self,
        address: u64,
    ) -> Option<u64> {
        if self.contains_address(address) {
            Some(address.saturating_sub(self.base_address))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectGraphExecutableRegionMutability {
    Immutable,
    Mutable,
}

impl EffectGraphExecutableRegionMutability {
    pub const fn is_mutable(self) -> bool {
        matches!(self, Self::Mutable)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectGraphExecutableRegion<'bytes> {
    normalized_region: EffectGraphNormalizedRegion,
    current_values: &'bytes [u8],
    mutability: EffectGraphExecutableRegionMutability,
    generation: u64,
}

impl<'bytes> EffectGraphExecutableRegion<'bytes> {
    pub fn new(
        normalized_region: EffectGraphNormalizedRegion,
        current_values: &'bytes [u8],
        mutability: EffectGraphExecutableRegionMutability,
        generation: u64,
    ) -> Self {
        debug_assert!(normalized_region.byte_count() as usize <= current_values.len());
        Self {
            normalized_region,
            current_values,
            mutability,
            generation,
        }
    }

    pub const fn normalized_region(self) -> EffectGraphNormalizedRegion {
        self.normalized_region
    }

    pub const fn base_address(self) -> u64 {
        self.normalized_region.base_address()
    }

    pub const fn byte_count(self) -> u64 {
        self.normalized_region.byte_count()
    }

    pub const fn end_address_exclusive(self) -> u64 {
        self.normalized_region.end_address_exclusive()
    }

    pub const fn mutability(self) -> EffectGraphExecutableRegionMutability {
        self.mutability
    }

    pub const fn generation(self) -> u64 {
        self.generation
    }

    pub const fn is_immutable(self) -> bool {
        matches!(self.mutability, EffectGraphExecutableRegionMutability::Immutable)
    }

    pub fn current_values(self) -> &'bytes [u8] {
        &self.current_values[..self.normalized_region.byte_count() as usize]
    }

    pub fn read_bytes(
        self,
        address: u64,
        byte_count: usize,
    ) -> Option<&'bytes [u8]> {
        if !self
            .normalized_region
            .contains_range(address, byte_count as u64)
        {
            return None;
        }

        let start_offset = address.saturating_sub(self.base_address()) as usize;
        let end_offset = start_offset.saturating_add(byte_count);
        self.current_values().get(start_offset..end_offset)
    }
}

#[cfg(test)]
mod tests {
    use super::{EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphNormalizedRegion};

    #[test]
    fn normalized_region_contains_half_open_address_range() {
        let region = EffectGraphNormalizedRegion::new(0x1000, 0x10);

        assert!(region.contains_address(0x1000));
        assert!(region.contains_address(0x100F));
        assert!(!region.contains_address(0x1010));
        assert_eq!(region.offset_for_address(0x1004), Some(4));
    }

    #[test]
    fn executable_region_reads_from_borrowed_bytes() {
        let bytes = [1, 2, 3, 4, 5, 6];
        let region = EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        );

        assert_eq!(region.read_bytes(0x0800_0002, 2), Some(&bytes[2..4]));
        assert_eq!(region.read_bytes(0x0800_0005, 2), None);
    }
}
