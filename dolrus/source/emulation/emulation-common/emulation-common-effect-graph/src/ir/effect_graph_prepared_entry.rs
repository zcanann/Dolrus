#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphPreparedMemoryEntryKind {
    #[default]
    None,
    BlockMemory,
    DenseMemory,
    DirectMemory,
}

impl EffectGraphPreparedMemoryEntryKind {
    pub const fn from_packed_key(key: u16) -> Self {
        match key {
            1 => Self::BlockMemory,
            2 => Self::DenseMemory,
            3 => Self::DirectMemory,
            _ => Self::None,
        }
    }

    pub const fn packed_key(self) -> u16 {
        match self {
            Self::None => 0,
            Self::BlockMemory => 1,
            Self::DenseMemory => 2,
            Self::DirectMemory => 3,
        }
    }

    pub const fn is_noop(self) -> bool {
        matches!(self, Self::None)
    }
}

#[cfg(test)]
mod tests {
    use super::EffectGraphPreparedMemoryEntryKind;

    #[test]
    fn zero_prepared_memory_entry_kind_is_noop() {
        assert_eq!(EffectGraphPreparedMemoryEntryKind::default(), EffectGraphPreparedMemoryEntryKind::None);
        assert_eq!(EffectGraphPreparedMemoryEntryKind::from_packed_key(0), EffectGraphPreparedMemoryEntryKind::None);
        assert!(EffectGraphPreparedMemoryEntryKind::None.is_noop());
    }

    #[test]
    fn prepared_memory_entry_kind_round_trips_packed_keys() {
        for entry_kind in [
            EffectGraphPreparedMemoryEntryKind::BlockMemory,
            EffectGraphPreparedMemoryEntryKind::DenseMemory,
            EffectGraphPreparedMemoryEntryKind::DirectMemory,
        ] {
            assert_eq!(EffectGraphPreparedMemoryEntryKind::from_packed_key(entry_kind.packed_key()), entry_kind);
        }
    }
}
