mod joybus;
mod mode_control;
mod payload_registers;
mod port_state;
mod register_write_dispatch;
mod serial_words;
mod transfer_lifecycle;

use crate::GbaSerialMode;

const GBA_SERIAL_CLOCK_SIGNAL_MASK: u16 = 0x0001;
const GBA_SERIAL_INPUT_SIGNAL_MASK: u16 = 0x0004;
const GBA_JOYBUS_CONTROL_ACTIVITY_MASK: u16 = 0x0007;
const GBA_JOYBUS_CONTROL_IRQ_ENABLE_MASK: u16 = 0x0040;
const GBA_JOYBUS_CONTROL_RESET_MASK: u16 = 0x0001;
const GBA_JOYBUS_CONTROL_RECEIVE_MASK: u16 = 0x0002;
const GBA_JOYBUS_CONTROL_TRANSFER_MASK: u16 = 0x0004;
const GBA_JOYBUS_STATUS_RECEIVE_MASK: u16 = 0x0002;
const GBA_JOYBUS_STATUS_TRANSFER_PENDING_MASK: u16 = 0x0008;
const GBA_JOYBUS_STATUS_WRITABLE_MASK: u16 = 0x0030;
const GBA_SERIAL_MAX_CONNECTED_DEVICE_COUNT: u8 = 3;
const GBA_SERIAL_MULTIPLAYER_STATUS_PRESERVE_MASK: u16 = 0x00FC;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaSerialController {
    active_transfer_cycle_count: Option<u32>,
    active_transfer_generation: Option<u64>,
    connected_device_count: u8,
    current_mode: GbaSerialMode,
    gpio_activity_pending: bool,
    multiplayer_device_id: u8,
    multiplayer_ready: bool,
    remaining_transfer_cycle_count: Option<u32>,
    transfer_generation_counter: u64,
    uart_activity_pending: bool,
}

impl Default for GbaSerialController {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaSerialController {
    pub fn new() -> Self {
        Self {
            active_transfer_cycle_count: None,
            active_transfer_generation: None,
            connected_device_count: 0,
            current_mode: GbaSerialMode::Gpio,
            gpio_activity_pending: false,
            multiplayer_device_id: 0,
            multiplayer_ready: true,
            remaining_transfer_cycle_count: None,
            transfer_generation_counter: 0,
            uart_activity_pending: false,
        }
    }
}
