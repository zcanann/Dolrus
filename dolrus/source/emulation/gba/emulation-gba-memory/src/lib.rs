mod gba_detached_memory;
mod gba_dma_memory_view;
mod gba_memory_device;
mod gba_memory_map;
mod gba_memory_region;
mod gba_video_ram;
mod gba_vram_access_policy;

#[cfg(test)]
mod gba_memory_map_device_routing_tests;
#[cfg(test)]
mod gba_memory_map_mmio_tests;
#[cfg(test)]
mod gba_memory_map_test_support;
#[cfg(test)]
mod gba_memory_map_unmapped_low_memory_tests;

pub use gba_detached_memory::GbaDetachedMemory;
pub use gba_memory_map::{
    GbaMemoryMap, GbaMemoryMapDirectSafeBulkCopyDestinationSurface, GbaMemoryMapDirectSafeBulkCopySourceSurface, GbaMemoryMapDirectSafeBulkCopySurface,
    GbaMemoryMapDirectSafeBulkFillSurface, GbaMemoryMapDirectSafeLoadSurface, GbaMemoryMapDirectSafeStoreSurface,
};
