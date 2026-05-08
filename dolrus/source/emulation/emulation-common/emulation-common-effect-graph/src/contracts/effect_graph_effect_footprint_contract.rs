#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphEffectFootprintAccess {
    #[default]
    Noop,
    Read,
    Write,
    ReadWrite,
    Barrier,
}

impl EffectGraphEffectFootprintAccess {
    pub const fn may_read(self) -> bool {
        matches!(self, Self::Read | Self::ReadWrite)
    }

    pub const fn may_write(self) -> bool {
        matches!(self, Self::Write | Self::ReadWrite)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphEffectFootprintDomain {
    #[default]
    Noop,
    CpuRegister,
    Memory,
    IoDomain,
    HostBuffer,
    Barrier,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphEffectBarrierKind {
    #[default]
    None,
    Mmio,
    DmaVisibleMemory,
    InterruptOrTimer,
    Audio,
    Serial,
    LowPower,
    Cartridge,
    SelfModifyingCode,
    UnknownAlias,
}

impl EffectGraphEffectBarrierKind {
    pub const fn mask(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Mmio => 1 << 0,
            Self::DmaVisibleMemory => 1 << 1,
            Self::InterruptOrTimer => 1 << 2,
            Self::Audio => 1 << 3,
            Self::Serial => 1 << 4,
            Self::LowPower => 1 << 5,
            Self::Cartridge => 1 << 6,
            Self::SelfModifyingCode => 1 << 7,
            Self::UnknownAlias => 1 << 8,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphEffectFootprint {
    domain: EffectGraphEffectFootprintDomain,
    access: EffectGraphEffectFootprintAccess,
    identity: u64,
    start: u64,
    byte_count: u64,
    barrier_mask: u32,
}

impl EffectGraphEffectFootprint {
    pub const fn register_read(register_mask: u64) -> Self {
        Self::register(register_mask, EffectGraphEffectFootprintAccess::Read)
    }

    pub const fn register_write(register_mask: u64) -> Self {
        Self::register(register_mask, EffectGraphEffectFootprintAccess::Write)
    }

    pub const fn register_read_write(register_mask: u64) -> Self {
        Self::register(register_mask, EffectGraphEffectFootprintAccess::ReadWrite)
    }

    const fn register(
        register_mask: u64,
        access: EffectGraphEffectFootprintAccess,
    ) -> Self {
        if register_mask == 0 {
            return Self::noop();
        }
        Self {
            domain: EffectGraphEffectFootprintDomain::CpuRegister,
            access,
            identity: register_mask,
            start: 0,
            byte_count: 0,
            barrier_mask: 0,
        }
    }

    pub const fn memory_read(
        start: u64,
        byte_count: u64,
    ) -> Self {
        Self::ranged(
            EffectGraphEffectFootprintDomain::Memory,
            EffectGraphEffectFootprintAccess::Read,
            0,
            start,
            byte_count,
        )
    }

    pub const fn memory_write(
        start: u64,
        byte_count: u64,
    ) -> Self {
        Self::ranged(
            EffectGraphEffectFootprintDomain::Memory,
            EffectGraphEffectFootprintAccess::Write,
            0,
            start,
            byte_count,
        )
    }

    pub const fn memory_read_write(
        start: u64,
        byte_count: u64,
    ) -> Self {
        Self::ranged(
            EffectGraphEffectFootprintDomain::Memory,
            EffectGraphEffectFootprintAccess::ReadWrite,
            0,
            start,
            byte_count,
        )
    }

    pub const fn io_domain_read(io_domain_id: u16) -> Self {
        Self::io_domain(io_domain_id, EffectGraphEffectFootprintAccess::Read)
    }

    pub const fn io_domain_write(io_domain_id: u16) -> Self {
        Self::io_domain(io_domain_id, EffectGraphEffectFootprintAccess::Write)
    }

    pub const fn io_domain_read_write(io_domain_id: u16) -> Self {
        Self::io_domain(io_domain_id, EffectGraphEffectFootprintAccess::ReadWrite)
    }

    const fn io_domain(
        io_domain_id: u16,
        access: EffectGraphEffectFootprintAccess,
    ) -> Self {
        Self {
            domain: EffectGraphEffectFootprintDomain::IoDomain,
            access,
            identity: io_domain_id as u64,
            start: 0,
            byte_count: 0,
            barrier_mask: 0,
        }
    }

    pub const fn host_buffer_read(
        buffer_id: u16,
        start: u64,
        byte_count: u64,
    ) -> Self {
        Self::ranged(
            EffectGraphEffectFootprintDomain::HostBuffer,
            EffectGraphEffectFootprintAccess::Read,
            buffer_id as u64,
            start,
            byte_count,
        )
    }

    pub const fn host_buffer_write(
        buffer_id: u16,
        start: u64,
        byte_count: u64,
    ) -> Self {
        Self::ranged(
            EffectGraphEffectFootprintDomain::HostBuffer,
            EffectGraphEffectFootprintAccess::Write,
            buffer_id as u64,
            start,
            byte_count,
        )
    }

    pub const fn host_buffer_read_write(
        buffer_id: u16,
        start: u64,
        byte_count: u64,
    ) -> Self {
        Self::ranged(
            EffectGraphEffectFootprintDomain::HostBuffer,
            EffectGraphEffectFootprintAccess::ReadWrite,
            buffer_id as u64,
            start,
            byte_count,
        )
    }

    const fn ranged(
        domain: EffectGraphEffectFootprintDomain,
        access: EffectGraphEffectFootprintAccess,
        identity: u64,
        start: u64,
        byte_count: u64,
    ) -> Self {
        if byte_count == 0 {
            return Self::noop();
        }
        Self {
            domain,
            access,
            identity,
            start,
            byte_count,
            barrier_mask: 0,
        }
    }

    pub const fn barrier(kind: EffectGraphEffectBarrierKind) -> Self {
        Self::barrier_mask(kind.mask())
    }

    pub const fn barrier_mask(barrier_mask: u32) -> Self {
        if barrier_mask == 0 {
            return Self::noop();
        }
        Self {
            domain: EffectGraphEffectFootprintDomain::Barrier,
            access: EffectGraphEffectFootprintAccess::Barrier,
            identity: 0,
            start: 0,
            byte_count: 0,
            barrier_mask,
        }
    }

    pub const fn noop() -> Self {
        Self {
            domain: EffectGraphEffectFootprintDomain::Noop,
            access: EffectGraphEffectFootprintAccess::Noop,
            identity: 0,
            start: 0,
            byte_count: 0,
            barrier_mask: 0,
        }
    }

    pub const fn domain(self) -> EffectGraphEffectFootprintDomain {
        self.domain
    }

    pub const fn access(self) -> EffectGraphEffectFootprintAccess {
        self.access
    }

    pub const fn identity(self) -> u64 {
        self.identity
    }

    pub const fn start(self) -> u64 {
        self.start
    }

    pub const fn byte_count(self) -> u64 {
        self.byte_count
    }

    pub const fn barrier_bits(self) -> u32 {
        self.barrier_mask
    }

    pub const fn is_noop(self) -> bool {
        matches!(self.domain, EffectGraphEffectFootprintDomain::Noop)
    }

    pub const fn is_barrier(self) -> bool {
        matches!(self.domain, EffectGraphEffectFootprintDomain::Barrier)
    }

    pub const fn may_read(self) -> bool {
        self.access.may_read()
    }

    pub const fn may_write(self) -> bool {
        self.access.may_write()
    }

    pub fn conflicts_with(
        self,
        other: Self,
    ) -> bool {
        if self.is_noop() || other.is_noop() {
            return false;
        }
        if self.is_barrier() || other.is_barrier() {
            return true;
        }
        if !self.access_conflicts_with(other) || self.domain != other.domain {
            return false;
        }
        match self.domain {
            EffectGraphEffectFootprintDomain::CpuRegister => self.identity & other.identity != 0,
            EffectGraphEffectFootprintDomain::Memory => ranges_overlap(self.start, self.byte_count, other.start, other.byte_count),
            EffectGraphEffectFootprintDomain::IoDomain => self.identity == other.identity,
            EffectGraphEffectFootprintDomain::HostBuffer => {
                self.identity == other.identity && ranges_overlap(self.start, self.byte_count, other.start, other.byte_count)
            }
            EffectGraphEffectFootprintDomain::Noop | EffectGraphEffectFootprintDomain::Barrier => false,
        }
    }

    fn access_conflicts_with(
        self,
        other: Self,
    ) -> bool {
        self.access.may_write() || other.access.may_write()
    }
}

fn ranges_overlap(
    left_start: u64,
    left_byte_count: u64,
    right_start: u64,
    right_byte_count: u64,
) -> bool {
    let left_end = left_start.saturating_add(left_byte_count);
    let right_end = right_start.saturating_add(right_byte_count);
    left_start < right_end && right_start < left_end
}

#[cfg(test)]
mod tests {
    use super::{EffectGraphEffectBarrierKind, EffectGraphEffectFootprint, EffectGraphEffectFootprintDomain};

    #[test]
    fn zero_footprint_is_noop_and_conflicts_with_nothing() {
        let noop = EffectGraphEffectFootprint::default();
        let write = EffectGraphEffectFootprint::memory_write(0x0200_0000, 4);

        assert!(noop.is_noop());
        assert!(!noop.conflicts_with(write));
        assert!(!write.conflicts_with(noop));
    }

    #[test]
    fn memory_footprints_conflict_only_when_write_ranges_overlap() {
        let read_a = EffectGraphEffectFootprint::memory_read(0x0200_0000, 16);
        let read_b = EffectGraphEffectFootprint::memory_read(0x0200_0008, 16);
        let write_b = EffectGraphEffectFootprint::memory_write(0x0200_0008, 16);
        let write_c = EffectGraphEffectFootprint::memory_write(0x0200_0020, 16);

        assert!(!read_a.conflicts_with(read_b));
        assert!(read_a.conflicts_with(write_b));
        assert!(write_b.conflicts_with(read_a));
        assert!(!read_a.conflicts_with(write_c));
    }

    #[test]
    fn register_footprints_conflict_on_shared_written_register_bits() {
        let read_r0_r1 = EffectGraphEffectFootprint::register_read(0b0011);
        let write_r1 = EffectGraphEffectFootprint::register_write(0b0010);
        let write_r2 = EffectGraphEffectFootprint::register_write(0b0100);

        assert!(read_r0_r1.conflicts_with(write_r1));
        assert!(!read_r0_r1.conflicts_with(write_r2));
    }

    #[test]
    fn host_buffer_footprints_are_separated_by_buffer_identity() {
        let write_buffer_0 = EffectGraphEffectFootprint::host_buffer_write(0, 0, 32);
        let read_buffer_0 = EffectGraphEffectFootprint::host_buffer_read(0, 16, 32);
        let read_buffer_1 = EffectGraphEffectFootprint::host_buffer_read(1, 16, 32);

        assert!(write_buffer_0.conflicts_with(read_buffer_0));
        assert!(!write_buffer_0.conflicts_with(read_buffer_1));
    }

    #[test]
    fn barriers_conflict_with_non_noop_work() {
        let barrier = EffectGraphEffectFootprint::barrier(EffectGraphEffectBarrierKind::DmaVisibleMemory);
        let write = EffectGraphEffectFootprint::memory_write(0x0200_0000, 4);

        assert_eq!(barrier.domain(), EffectGraphEffectFootprintDomain::Barrier);
        assert!(barrier.conflicts_with(write));
        assert!(write.conflicts_with(barrier));
    }
}
