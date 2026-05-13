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
pub enum EffectGraphEffectFootprintCompositionDecisionKind {
    #[default]
    Noop,
    ParallelCandidate,
    OrderedDependency,
    BarrierDependency,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphEffectFootprintCompositionDecision {
    kind: EffectGraphEffectFootprintCompositionDecisionKind,
    left_footprint_index_plus_one: u32,
    right_footprint_index_plus_one: u32,
}

impl EffectGraphEffectFootprintCompositionDecision {
    pub fn between(
        left_footprints: &[EffectGraphEffectFootprint],
        right_footprints: &[EffectGraphEffectFootprint],
    ) -> Self {
        let mut saw_left_work = false;
        let mut saw_right_work = false;

        for (left_footprint_index, left_footprint) in left_footprints.iter().copied().enumerate() {
            if left_footprint.is_noop() {
                continue;
            }
            saw_left_work = true;
            for (right_footprint_index, right_footprint) in right_footprints.iter().copied().enumerate() {
                if right_footprint.is_noop() {
                    continue;
                }
                saw_right_work = true;
                if left_footprint.is_barrier() || right_footprint.is_barrier() {
                    return Self::new(
                        EffectGraphEffectFootprintCompositionDecisionKind::BarrierDependency,
                        left_footprint_index,
                        right_footprint_index,
                    );
                }
                if left_footprint.conflicts_with(right_footprint) {
                    return Self::new(
                        EffectGraphEffectFootprintCompositionDecisionKind::OrderedDependency,
                        left_footprint_index,
                        right_footprint_index,
                    );
                }
            }
        }

        if !saw_left_work || !saw_right_work {
            return Self::default();
        }

        Self {
            kind: EffectGraphEffectFootprintCompositionDecisionKind::ParallelCandidate,
            left_footprint_index_plus_one: 0,
            right_footprint_index_plus_one: 0,
        }
    }

    const fn new(
        kind: EffectGraphEffectFootprintCompositionDecisionKind,
        left_footprint_index: usize,
        right_footprint_index: usize,
    ) -> Self {
        Self {
            kind,
            left_footprint_index_plus_one: pack_footprint_index_plus_one(left_footprint_index),
            right_footprint_index_plus_one: pack_footprint_index_plus_one(right_footprint_index),
        }
    }

    pub const fn kind(self) -> EffectGraphEffectFootprintCompositionDecisionKind {
        self.kind
    }

    pub const fn is_noop(self) -> bool {
        matches!(self.kind, EffectGraphEffectFootprintCompositionDecisionKind::Noop)
    }

    pub const fn is_parallel_candidate(self) -> bool {
        matches!(self.kind, EffectGraphEffectFootprintCompositionDecisionKind::ParallelCandidate)
    }

    pub const fn left_footprint_index(self) -> Option<usize> {
        unpack_footprint_index_plus_one(self.left_footprint_index_plus_one)
    }

    pub const fn right_footprint_index(self) -> Option<usize> {
        unpack_footprint_index_plus_one(self.right_footprint_index_plus_one)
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

const fn pack_footprint_index_plus_one(footprint_index: usize) -> u32 {
    if footprint_index >= u32::MAX as usize {
        u32::MAX
    } else {
        footprint_index as u32 + 1
    }
}

const fn unpack_footprint_index_plus_one(footprint_index_plus_one: u32) -> Option<usize> {
    if footprint_index_plus_one == 0 {
        None
    } else {
        Some((footprint_index_plus_one - 1) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EffectGraphEffectBarrierKind, EffectGraphEffectFootprint, EffectGraphEffectFootprintCompositionDecision,
        EffectGraphEffectFootprintCompositionDecisionKind, EffectGraphEffectFootprintDomain,
    };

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

    #[test]
    fn composition_decision_treats_disjoint_writes_as_parallel_candidate() {
        let left_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        let right_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0020, 16)];
        let decision = EffectGraphEffectFootprintCompositionDecision::between(&left_footprints, &right_footprints);

        assert_eq!(decision.kind(), EffectGraphEffectFootprintCompositionDecisionKind::ParallelCandidate);
        assert!(decision.is_parallel_candidate());
        assert_eq!(decision.left_footprint_index(), None);
        assert_eq!(decision.right_footprint_index(), None);
    }

    #[test]
    fn composition_decision_orders_overlapping_memory_read_write() {
        let left_footprints = [EffectGraphEffectFootprint::memory_read(0x0200_0000, 16)];
        let right_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0008, 16)];
        let decision = EffectGraphEffectFootprintCompositionDecision::between(&left_footprints, &right_footprints);

        assert_eq!(decision.kind(), EffectGraphEffectFootprintCompositionDecisionKind::OrderedDependency);
        assert_eq!(decision.left_footprint_index(), Some(0));
        assert_eq!(decision.right_footprint_index(), Some(0));
    }

    #[test]
    fn composition_decision_reports_barriers_before_parallel_candidate() {
        let left_footprints = [
            EffectGraphEffectFootprint::memory_write(0x0200_0000, 16),
            EffectGraphEffectFootprint::barrier(EffectGraphEffectBarrierKind::UnknownAlias),
        ];
        let right_footprints = [EffectGraphEffectFootprint::memory_write(0x0300_0000, 16)];
        let decision = EffectGraphEffectFootprintCompositionDecision::between(&left_footprints, &right_footprints);

        assert_eq!(decision.kind(), EffectGraphEffectFootprintCompositionDecisionKind::BarrierDependency);
        assert_eq!(decision.left_footprint_index(), Some(1));
        assert_eq!(decision.right_footprint_index(), Some(0));
    }

    #[test]
    fn composition_decision_ignores_noop_footprints() {
        let left_footprints = [
            EffectGraphEffectFootprint::noop(),
            EffectGraphEffectFootprint::memory_read(0x0200_0000, 16),
        ];
        let right_footprints = [
            EffectGraphEffectFootprint::noop(),
            EffectGraphEffectFootprint::memory_write(0x0200_0008, 16),
        ];
        let decision = EffectGraphEffectFootprintCompositionDecision::between(&left_footprints, &right_footprints);

        assert_eq!(decision.kind(), EffectGraphEffectFootprintCompositionDecisionKind::OrderedDependency);
        assert_eq!(decision.left_footprint_index(), Some(1));
        assert_eq!(decision.right_footprint_index(), Some(1));
    }

    #[test]
    fn composition_decision_is_noop_without_work_on_both_sides() {
        let left_footprints = [EffectGraphEffectFootprint::memory_write(0x0200_0000, 16)];
        let right_footprints = [EffectGraphEffectFootprint::noop()];
        let decision = EffectGraphEffectFootprintCompositionDecision::between(&left_footprints, &right_footprints);

        assert!(decision.is_noop());
    }
}
