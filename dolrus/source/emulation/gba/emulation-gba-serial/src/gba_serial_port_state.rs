use crate::{GbaSerialJoybusCommand, GbaSerialMode, GbaSerialTransferRequest, GbaSerialUnsupportedActivity};

const GBA_JOYBUS_STATUS_TRANSFER_PENDING_MASK: u16 = 0x0008;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaSerialPortState {
    connected_device_count: u8,
    gpio_activity_pending: bool,
    joybus_control: u16,
    joybus_receive_data: u32,
    joybus_status: u16,
    joybus_transmit_data: u32,
    mode: GbaSerialMode,
    multiplayer_device_id: u8,
    multiplayer_ready: bool,
    multiplayer_receive_data: [u16; 4],
    multiplayer_send_data: u16,
    normal_8_data: u8,
    normal_32_data: u32,
    active_transfer_generation: Option<u64>,
    remaining_transfer_cycle_count: Option<u32>,
    configured_transfer_cycle_count: Option<u32>,
    transfer_cycle_count: Option<u32>,
    uart_activity_pending: bool,
}

impl GbaSerialPortState {
    pub(crate) const fn new(
        connected_device_count: u8,
        gpio_activity_pending: bool,
        joybus_control: u16,
        joybus_receive_data: u32,
        joybus_status: u16,
        joybus_transmit_data: u32,
        mode: GbaSerialMode,
        multiplayer_device_id: u8,
        multiplayer_ready: bool,
        multiplayer_receive_data: [u16; 4],
        multiplayer_send_data: u16,
        normal_8_data: u8,
        normal_32_data: u32,
        active_transfer_generation: Option<u64>,
        remaining_transfer_cycle_count: Option<u32>,
        configured_transfer_cycle_count: Option<u32>,
        transfer_cycle_count: Option<u32>,
        uart_activity_pending: bool,
    ) -> Self {
        Self {
            connected_device_count,
            gpio_activity_pending,
            joybus_control,
            joybus_receive_data,
            joybus_status,
            joybus_transmit_data,
            mode,
            multiplayer_device_id,
            multiplayer_ready,
            multiplayer_receive_data,
            multiplayer_send_data,
            normal_8_data,
            normal_32_data,
            active_transfer_generation,
            remaining_transfer_cycle_count,
            configured_transfer_cycle_count,
            transfer_cycle_count,
            uart_activity_pending,
        }
    }

    pub const fn connected_device_count(&self) -> u8 {
        self.connected_device_count
    }

    pub const fn gpio_activity_pending(&self) -> bool {
        self.gpio_activity_pending
    }

    pub const fn joybus_control(&self) -> u16 {
        self.joybus_control
    }

    pub const fn joybus_receive_data(&self) -> u32 {
        self.joybus_receive_data
    }

    pub const fn joybus_status(&self) -> u16 {
        self.joybus_status
    }

    pub const fn joybus_transmit_data(&self) -> u32 {
        self.joybus_transmit_data
    }

    pub const fn mode(&self) -> GbaSerialMode {
        self.mode
    }

    pub const fn multiplayer_device_id(&self) -> u8 {
        self.multiplayer_device_id
    }

    pub const fn multiplayer_ready(&self) -> bool {
        self.multiplayer_ready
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

    pub const fn active_transfer_generation(&self) -> Option<u64> {
        self.active_transfer_generation
    }

    pub const fn remaining_transfer_cycle_count(&self) -> Option<u32> {
        self.remaining_transfer_cycle_count
    }

    pub const fn configured_transfer_cycle_count(&self) -> Option<u32> {
        self.configured_transfer_cycle_count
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

    pub const fn uart_activity_pending(&self) -> bool {
        self.uart_activity_pending
    }

    pub const fn pending_joybus_host_command(&self) -> Option<GbaSerialJoybusCommand> {
        if matches!(self.mode, GbaSerialMode::JoyBus) && (self.joybus_status & GBA_JOYBUS_STATUS_TRANSFER_PENDING_MASK) != 0 {
            return Some(GbaSerialJoybusCommand::Transfer);
        }

        None
    }

    pub const fn joybus_activity_pending(&self) -> bool {
        self.pending_joybus_host_command().is_some()
    }

    pub const fn unsupported_activity(&self) -> Option<GbaSerialUnsupportedActivity> {
        if matches!(self.mode, GbaSerialMode::Uart) && self.uart_activity_pending {
            return Some(GbaSerialUnsupportedActivity::Uart);
        }

        if matches!(self.mode, GbaSerialMode::Gpio) && self.gpio_activity_pending {
            return Some(GbaSerialUnsupportedActivity::Gpio);
        }

        if self.pending_joybus_host_command().is_some() {
            return Some(GbaSerialUnsupportedActivity::JoyBus);
        }

        None
    }

    pub fn active_transfer(&self) -> Option<GbaSerialTransferRequest> {
        let (remaining_cycle_count, total_cycle_count) = match (self.remaining_transfer_cycle_count, self.transfer_cycle_count) {
            (Some(remaining_cycle_count), Some(total_cycle_count)) => (remaining_cycle_count, total_cycle_count),
            _ => return None,
        };

        match self.mode {
            GbaSerialMode::Multiplayer => Some(GbaSerialTransferRequest::Multiplayer {
                connected_device_count: self.connected_device_count,
                device_id: self.multiplayer_device_id,
                send_data: self.multiplayer_send_data,
                remaining_cycle_count,
                total_cycle_count,
            }),
            GbaSerialMode::Normal8 => Some(GbaSerialTransferRequest::Normal8 {
                send_data: self.normal_8_data,
                remaining_cycle_count,
                total_cycle_count,
            }),
            GbaSerialMode::Normal32 => Some(GbaSerialTransferRequest::Normal32 {
                send_data: self.normal_32_data,
                remaining_cycle_count,
                total_cycle_count,
            }),
            GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => None,
        }
    }
}
