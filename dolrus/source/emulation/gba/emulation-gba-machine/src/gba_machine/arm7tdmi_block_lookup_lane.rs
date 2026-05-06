use common_errors::DolrusError;
use common_types::ArenaHandle;

pub(super) const GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES: u32 = 1024;

#[derive(Debug)]
pub(super) struct Arm7tdmiBlockLookupLane {
    base_address: u32,
    region_byte_len: u32,
    instruction_width_bytes: u8,
    page_size_bytes: u32,
    slots_per_page: u32,
    page_memory_generations: Vec<u32>,
    page_first_slot_indices: Vec<u32>,
    block_handles: Vec<ArenaHandle>,
    valid_tags: Vec<u32>,
}

impl Arm7tdmiBlockLookupLane {
    const UNALLOCATED_PAGE_SLOT_INDEX: u32 = u32::MAX;

    pub(super) fn new(
        base_address: u32,
        region_byte_len: u32,
        instruction_width_bytes: u8,
    ) -> Self {
        let page_count = region_byte_len.div_ceil(GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES) as usize;
        Self {
            base_address,
            region_byte_len,
            instruction_width_bytes,
            page_size_bytes: GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES,
            slots_per_page: GBA_ARM7TDMI_BLOCK_CACHE_PAGE_SIZE_BYTES / u32::from(instruction_width_bytes),
            page_memory_generations: vec![1; page_count],
            page_first_slot_indices: vec![Self::UNALLOCATED_PAGE_SLOT_INDEX; page_count],
            block_handles: Vec::new(),
            valid_tags: Vec::new(),
        }
    }

    pub(super) fn reset(&mut self) {
        self.page_memory_generations.fill(1);
        self.page_first_slot_indices
            .fill(Self::UNALLOCATED_PAGE_SLOT_INDEX);
        self.block_handles.clear();
        self.valid_tags.clear();
    }

    pub(super) fn reserve_slot_capacity_for_byte_len(
        &mut self,
        byte_len: u32,
    ) {
        let slot_count = self.slot_count_for_byte_len(byte_len);
        reserve_vec_min_capacity(&mut self.block_handles, slot_count);
        reserve_vec_min_capacity(&mut self.valid_tags, slot_count);
    }

    pub(super) fn invalidate_local_address_range(
        &mut self,
        local_address: u32,
        byte_count: u32,
    ) {
        let Some(address_offset) = self.local_address_offset(local_address) else {
            return;
        };
        let Some(last_byte_offset) = address_offset
            .checked_add(byte_count.saturating_sub(1))
            .map(|end_offset| end_offset.min(self.region_byte_len.saturating_sub(1)))
        else {
            return;
        };

        let first_page_index = (address_offset / self.page_size_bytes) as usize;
        let last_page_index = (last_byte_offset / self.page_size_bytes) as usize;
        for page_index in first_page_index..=last_page_index {
            let next_generation = self.page_memory_generations[page_index].wrapping_add(1);
            self.page_memory_generations[page_index] = if next_generation == 0 { 1 } else { next_generation };
        }
    }

    pub(super) fn cached_block_slot_state(
        &self,
        local_address: u32,
    ) -> Result<Option<Option<ArenaHandle>>, DolrusError> {
        let Some(address_offset) = self.local_address_offset(local_address) else {
            return Ok(None);
        };
        let page_index = (address_offset / self.page_size_bytes) as usize;
        let first_slot_index = self.page_first_slot_indices[page_index];
        if first_slot_index == Self::UNALLOCATED_PAGE_SLOT_INDEX {
            return Ok(None);
        }

        let slot_index = self.slot_index_for_address_offset(page_index, address_offset)?;
        if self.valid_tags[slot_index] != self.page_memory_generations[page_index] {
            return Ok(None);
        }

        let cached_handle = self.block_handles[slot_index];
        if cached_handle.is_dummy() {
            return Ok(Some(None));
        }

        Ok(Some(Some(cached_handle)))
    }

    pub(super) fn store_cached_block_handle(
        &mut self,
        local_address: u32,
        cached_handle: Option<ArenaHandle>,
    ) -> Result<(), DolrusError> {
        let Some(address_offset) = self.local_address_offset(local_address) else {
            return Ok(());
        };
        let page_index = (address_offset / self.page_size_bytes) as usize;
        let slot_index = self.ensure_slot_storage_for_address_offset(page_index, address_offset)?;
        self.block_handles[slot_index] = cached_handle.unwrap_or_default();
        self.valid_tags[slot_index] = self.page_memory_generations[page_index];
        Ok(())
    }

    pub(super) fn page_generation(
        &self,
        local_address: u32,
    ) -> Option<u32> {
        let address_offset = self.local_address_offset(local_address)?;
        let page_index = (address_offset / self.page_size_bytes) as usize;
        Some(self.page_memory_generations[page_index])
    }

    pub(super) fn page_end_local_address(
        &self,
        local_address: u32,
    ) -> Option<u32> {
        let address_offset = self.local_address_offset(local_address)?;
        let page_start_offset = (address_offset / self.page_size_bytes) * self.page_size_bytes;
        page_start_offset
            .checked_add(self.page_size_bytes)
            .map(|page_end_offset| page_end_offset.min(self.region_byte_len))
            .and_then(|page_end_offset| self.base_address.checked_add(page_end_offset))
    }

    pub(super) fn page_count_for_byte_len(
        &self,
        byte_len: u32,
    ) -> usize {
        let capped_byte_len = byte_len.min(self.region_byte_len);
        if capped_byte_len == 0 {
            return 0;
        }

        capped_byte_len.div_ceil(self.page_size_bytes) as usize
    }

    #[cfg(test)]
    pub(crate) fn has_reserved_slot_capacity_for_byte_len(
        &self,
        byte_len: u32,
    ) -> bool {
        self.block_handles.capacity() >= self.slot_count_for_byte_len(byte_len)
    }

    fn local_address_offset(
        &self,
        local_address: u32,
    ) -> Option<u32> {
        let address_offset = local_address.checked_sub(self.base_address)?;
        if address_offset >= self.region_byte_len {
            return None;
        }

        Some(address_offset)
    }

    fn ensure_slot_storage_for_address_offset(
        &mut self,
        page_index: usize,
        address_offset: u32,
    ) -> Result<usize, DolrusError> {
        let first_slot_index = self.page_first_slot_indices[page_index];
        let first_slot_index = if first_slot_index == Self::UNALLOCATED_PAGE_SLOT_INDEX {
            let first_slot_index = self.block_handles.len();
            let slot_count = self.slots_per_page as usize;
            let next_slot_len = first_slot_index
                .checked_add(slot_count)
                .ok_or_else(|| DolrusError::new("ARM7TDMI block cache slot storage length overflowed"))?;
            self.block_handles.resize(next_slot_len, ArenaHandle::default());
            self.valid_tags.resize(next_slot_len, 0);
            self.page_first_slot_indices[page_index] = first_slot_index as u32;
            first_slot_index as u32
        } else {
            first_slot_index
        };

        let slot_index_in_page = ((address_offset % self.page_size_bytes) / u32::from(self.instruction_width_bytes)) as usize;
        (first_slot_index as usize)
            .checked_add(slot_index_in_page)
            .ok_or_else(|| DolrusError::new("ARM7TDMI block cache slot index overflowed"))
    }

    fn slot_index_for_address_offset(
        &self,
        page_index: usize,
        address_offset: u32,
    ) -> Result<usize, DolrusError> {
        let first_slot_index = self.page_first_slot_indices[page_index];
        if first_slot_index == Self::UNALLOCATED_PAGE_SLOT_INDEX {
            return Err(DolrusError::new("ARM7TDMI block cache page slot storage was not allocated before slot lookup"));
        }

        let slot_index_in_page = ((address_offset % self.page_size_bytes) / u32::from(self.instruction_width_bytes)) as usize;
        (first_slot_index as usize)
            .checked_add(slot_index_in_page)
            .ok_or_else(|| DolrusError::new("ARM7TDMI block cache slot index overflowed"))
    }

    fn slot_count_for_byte_len(
        &self,
        byte_len: u32,
    ) -> usize {
        let capped_byte_len = byte_len.min(self.region_byte_len);
        if capped_byte_len == 0 {
            return 0;
        }

        let page_count = capped_byte_len.div_ceil(self.page_size_bytes) as usize;
        page_count.saturating_mul(self.slots_per_page as usize)
    }
}

fn reserve_vec_min_capacity<T>(
    vec: &mut Vec<T>,
    min_capacity: usize,
) {
    if vec.capacity() < min_capacity {
        vec.reserve(min_capacity - vec.capacity());
    }
}
