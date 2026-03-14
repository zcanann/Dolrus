use crate::GbaSerialMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaSerialTransferRequest {
    Multiplayer {
        connected_device_count: u8,
        device_id: u8,
        send_data: u16,
        remaining_cycle_count: u32,
        total_cycle_count: u32,
    },
    Normal8 {
        send_data: u8,
        remaining_cycle_count: u32,
        total_cycle_count: u32,
    },
    Normal32 {
        send_data: u32,
        remaining_cycle_count: u32,
        total_cycle_count: u32,
    },
}

impl GbaSerialTransferRequest {
    pub const fn mode(&self) -> GbaSerialMode {
        match self {
            Self::Multiplayer { .. } => GbaSerialMode::Multiplayer,
            Self::Normal8 { .. } => GbaSerialMode::Normal8,
            Self::Normal32 { .. } => GbaSerialMode::Normal32,
        }
    }

    pub const fn remaining_cycle_count(&self) -> u32 {
        match self {
            Self::Multiplayer { remaining_cycle_count, .. } | Self::Normal8 { remaining_cycle_count, .. } | Self::Normal32 { remaining_cycle_count, .. } => {
                *remaining_cycle_count
            }
        }
    }

    pub const fn total_cycle_count(&self) -> u32 {
        match self {
            Self::Multiplayer { total_cycle_count, .. } | Self::Normal8 { total_cycle_count, .. } | Self::Normal32 { total_cycle_count, .. } => {
                *total_cycle_count
            }
        }
    }

    pub const fn ready_to_finish(&self) -> bool {
        self.remaining_cycle_count() == 0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaSerialTransferCompletion {
    Multiplayer { received_data: [u16; 4] },
    Normal8 { received_value: u8 },
    Normal32 { received_value: u32 },
}

impl GbaSerialTransferCompletion {
    pub const fn mode(&self) -> GbaSerialMode {
        match self {
            Self::Multiplayer { .. } => GbaSerialMode::Multiplayer,
            Self::Normal8 { .. } => GbaSerialMode::Normal8,
            Self::Normal32 { .. } => GbaSerialMode::Normal32,
        }
    }
}
