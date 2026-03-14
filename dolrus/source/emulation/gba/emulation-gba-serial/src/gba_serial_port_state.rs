use crate::GbaSerialMode;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaSerialPortState {
    connected_device_count: u8,
    mode: GbaSerialMode,
    multiplayer_device_id: u8,
    multiplayer_receive_data: [u16; 4],
    multiplayer_send_data: u16,
    normal_8_data: u8,
    normal_32_data: u32,
    remaining_transfer_cycle_count: Option<u32>,
    transfer_cycle_count: Option<u32>,
}

impl GbaSerialPortState {
    pub(crate) const fn new(
        connected_device_count: u8,
        mode: GbaSerialMode,
        multiplayer_device_id: u8,
        multiplayer_receive_data: [u16; 4],
        multiplayer_send_data: u16,
        normal_8_data: u8,
        normal_32_data: u32,
        remaining_transfer_cycle_count: Option<u32>,
        transfer_cycle_count: Option<u32>,
    ) -> Self {
        Self {
            connected_device_count,
            mode,
            multiplayer_device_id,
            multiplayer_receive_data,
            multiplayer_send_data,
            normal_8_data,
            normal_32_data,
            remaining_transfer_cycle_count,
            transfer_cycle_count,
        }
    }

    pub const fn connected_device_count(&self) -> u8 {
        self.connected_device_count
    }

    pub const fn mode(&self) -> GbaSerialMode {
        self.mode
    }

    pub const fn multiplayer_device_id(&self) -> u8 {
        self.multiplayer_device_id
    }

    pub const fn multiplayer_receive_data(&self) -> [u16; 4] {
        self.multiplayer_receive_data
    }

    pub const fn multiplayer_send_data(&self) -> u16 {
        self.multiplayer_send_data
    }

    pub const fn normal_8_data(&self) -> u8 {
        self.normal_8_data
    }

    pub const fn normal_32_data(&self) -> u32 {
        self.normal_32_data
    }

    pub const fn remaining_transfer_cycle_count(&self) -> Option<u32> {
        self.remaining_transfer_cycle_count
    }

    pub const fn transfer_in_progress(&self) -> bool {
        self.remaining_transfer_cycle_count.is_some()
    }

    pub const fn transfer_ready_to_finish(&self) -> bool {
        matches!(self.remaining_transfer_cycle_count, Some(0))
    }

    pub const fn transfer_cycle_count(&self) -> Option<u32> {
        self.transfer_cycle_count
    }
}
