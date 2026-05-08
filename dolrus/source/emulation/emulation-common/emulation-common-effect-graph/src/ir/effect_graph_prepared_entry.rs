use crate::EffectInstructionSet;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct EffectGraphPreparedEntryKey {
    instruction_set: EffectInstructionSet,
    entry_address: u64,
    executable_region_generation: u64,
}

impl Default for EffectGraphPreparedEntryKey {
    fn default() -> Self {
        Self {
            instruction_set: EffectInstructionSet::new(0),
            entry_address: 0,
            executable_region_generation: 0,
        }
    }
}

impl EffectGraphPreparedEntryKey {
    pub const fn new(
        entry_address: u64,
        instruction_set: EffectInstructionSet,
        executable_region_generation: u64,
    ) -> Self {
        Self {
            instruction_set,
            entry_address,
            executable_region_generation,
        }
    }

    pub const fn instruction_set(self) -> EffectInstructionSet {
        self.instruction_set
    }

    pub const fn entry_address(self) -> u64 {
        self.entry_address
    }

    pub const fn executable_region_generation(self) -> u64 {
        self.executable_region_generation
    }

    pub const fn is_dummy(self) -> bool {
        self.instruction_set.id() == 0 && self.entry_address == 0 && self.executable_region_generation == 0
    }
}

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
    use super::{EffectGraphPreparedEntryKey, EffectGraphPreparedMemoryEntryKind};
    use crate::EffectInstructionSet;

    #[test]
    fn default_prepared_entry_key_is_dummy() {
        assert!(EffectGraphPreparedEntryKey::default().is_dummy());
    }

    #[test]
    fn prepared_entry_key_orders_by_instruction_set_address_and_generation() {
        let older_thumb_key = EffectGraphPreparedEntryKey::new(0x0800_0000, EffectInstructionSet::ARM7TDMI_THUMB, 1);
        let newer_thumb_key = EffectGraphPreparedEntryKey::new(0x0800_0000, EffectInstructionSet::ARM7TDMI_THUMB, 2);
        let later_thumb_key = EffectGraphPreparedEntryKey::new(0x0800_0002, EffectInstructionSet::ARM7TDMI_THUMB, 1);
        let arm_key = EffectGraphPreparedEntryKey::new(0x0800_0000, EffectInstructionSet::ARM7TDMI_ARM, 1);

        assert!(arm_key < older_thumb_key);
        assert!(older_thumb_key < later_thumb_key);
        assert!(older_thumb_key < newer_thumb_key);
    }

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
