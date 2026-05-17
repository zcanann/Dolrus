use crate::{EffectGraphEffectBarrierKind, EffectGraphEffectFootprint};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphBulkMemoryPlanFootprints {
    register_guard_footprint: EffectGraphEffectFootprint,
    source_footprint: EffectGraphEffectFootprint,
    destination_footprint: EffectGraphEffectFootprint,
    barrier_footprint: EffectGraphEffectFootprint,
}

impl EffectGraphBulkMemoryPlanFootprints {
    pub(crate) const fn new(
        register_guard_footprint: EffectGraphEffectFootprint,
        source_footprint: EffectGraphEffectFootprint,
        destination_footprint: EffectGraphEffectFootprint,
        barrier_footprint: EffectGraphEffectFootprint,
    ) -> Self {
        Self {
            register_guard_footprint,
            source_footprint,
            destination_footprint,
            barrier_footprint,
        }
    }

    pub(crate) const fn with_barrier(
        register_guard_footprint: EffectGraphEffectFootprint,
        barrier_kind: EffectGraphEffectBarrierKind,
    ) -> Self {
        Self {
            register_guard_footprint,
            source_footprint: EffectGraphEffectFootprint::noop(),
            destination_footprint: EffectGraphEffectFootprint::noop(),
            barrier_footprint: EffectGraphEffectFootprint::barrier(barrier_kind),
        }
    }

    pub const fn fill(
        register_guard_footprint: EffectGraphEffectFootprint,
        destination_start_address: u64,
        transfer_byte_count: u64,
    ) -> Self {
        Self {
            register_guard_footprint,
            source_footprint: EffectGraphEffectFootprint::noop(),
            destination_footprint: EffectGraphEffectFootprint::memory_write(destination_start_address, transfer_byte_count),
            barrier_footprint: EffectGraphEffectFootprint::noop(),
        }
    }

    pub const fn copy(
        register_guard_footprint: EffectGraphEffectFootprint,
        source_start_address: u64,
        destination_start_address: u64,
        transfer_byte_count: u64,
    ) -> Self {
        Self {
            register_guard_footprint,
            source_footprint: EffectGraphEffectFootprint::memory_read(source_start_address, transfer_byte_count),
            destination_footprint: EffectGraphEffectFootprint::memory_write(destination_start_address, transfer_byte_count),
            barrier_footprint: EffectGraphEffectFootprint::noop(),
        }
    }

    pub const fn register_guard_footprint(self) -> EffectGraphEffectFootprint {
        self.register_guard_footprint
    }

    pub const fn source_footprint(self) -> EffectGraphEffectFootprint {
        self.source_footprint
    }

    pub const fn destination_footprint(self) -> EffectGraphEffectFootprint {
        self.destination_footprint
    }

    pub const fn barrier_footprint(self) -> EffectGraphEffectFootprint {
        self.barrier_footprint
    }

    pub const fn has_barrier(self) -> bool {
        self.barrier_footprint.is_barrier()
    }

    pub const fn is_noop(self) -> bool {
        self.register_guard_footprint.is_noop() && self.source_footprint.is_noop() && self.destination_footprint.is_noop() && self.barrier_footprint.is_noop()
    }

    pub const fn footprints(self) -> [EffectGraphEffectFootprint; 4] {
        [
            self.register_guard_footprint,
            self.source_footprint,
            self.destination_footprint,
            self.barrier_footprint,
        ]
    }
}
