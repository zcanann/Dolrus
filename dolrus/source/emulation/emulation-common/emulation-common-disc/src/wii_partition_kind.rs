#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WiiPartitionKind {
    Data,
    Update,
    ChannelInstaller,
    Unknown(u32),
}

impl WiiPartitionKind {
    pub const fn from_type_code(type_code: u32) -> Self {
        match type_code {
            0 => Self::Data,
            1 => Self::Update,
            2 => Self::ChannelInstaller,
            _ => Self::Unknown(type_code),
        }
    }

    pub const fn type_code(self) -> u32 {
        match self {
            Self::Data => 0,
            Self::Update => 1,
            Self::ChannelInstaller => 2,
            Self::Unknown(type_code) => type_code,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WiiPartitionKind;

    #[test]
    fn maps_known_partition_type_codes() {
        assert_eq!(WiiPartitionKind::from_type_code(0), WiiPartitionKind::Data);
        assert_eq!(WiiPartitionKind::from_type_code(1), WiiPartitionKind::Update);
        assert_eq!(WiiPartitionKind::from_type_code(2), WiiPartitionKind::ChannelInstaller);
    }

    #[test]
    fn preserves_unknown_partition_type_codes() {
        let partition_kind = WiiPartitionKind::from_type_code(99);

        assert_eq!(partition_kind, WiiPartitionKind::Unknown(99));
        assert_eq!(partition_kind.type_code(), 99);
    }
}
