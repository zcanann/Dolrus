use crate::GbaSerialMultiplayerBaudRate;

const GBA_SERIAL_NORMAL_CLOCK_MASK: u16 = 0x0001;
const GBA_SERIAL_NORMAL_INTERNAL_CLOCK_MASK: u16 = 0x0002;
const GBA_SERIAL_NORMAL_SERIAL_IN_MASK: u16 = 0x0004;
const GBA_SERIAL_NORMAL_START_MASK: u16 = 0x0080;
const GBA_SERIAL_MULTIPLAYER_SLAVE_MASK: u16 = 0x0004;
const GBA_SERIAL_MULTIPLAYER_READY_MASK: u16 = 0x0008;
const GBA_SERIAL_MULTIPLAYER_ID_MASK: u16 = 0x0030;
const GBA_SERIAL_MULTIPLAYER_ID_SHIFT: u8 = 4;
const GBA_SERIAL_MULTIPLAYER_BUSY_MASK: u16 = 0x0080;
const GBA_SERIAL_IRQ_ENABLE_MASK: u16 = 0x4000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaSerialControl {
    register_value: u16,
}

impl GbaSerialControl {
    pub(crate) const fn new(register_value: u16) -> Self {
        Self { register_value }
    }

    pub(crate) const fn register_value(self) -> u16 {
        self.register_value
    }

    pub(crate) const fn irq_enabled(self) -> bool {
        self.register_value & GBA_SERIAL_IRQ_ENABLE_MASK != 0
    }

    pub(crate) const fn multiplayer_baud_rate(self) -> GbaSerialMultiplayerBaudRate {
        GbaSerialMultiplayerBaudRate::from_control_bits(self.register_value)
    }

    pub(crate) const fn multiplayer_busy(self) -> bool {
        self.register_value & GBA_SERIAL_MULTIPLAYER_BUSY_MASK != 0
    }

    pub(crate) const fn multiplayer_ready(self) -> bool {
        self.register_value & GBA_SERIAL_MULTIPLAYER_READY_MASK != 0
    }

    pub(crate) const fn normal_serial_clock_high(self) -> bool {
        self.register_value & GBA_SERIAL_NORMAL_CLOCK_MASK != 0
    }

    pub(crate) const fn normal_start_requested(self) -> bool {
        self.register_value & GBA_SERIAL_NORMAL_START_MASK != 0
    }

    pub(crate) const fn normal_uses_internal_clock(self) -> bool {
        self.register_value & GBA_SERIAL_NORMAL_INTERNAL_CLOCK_MASK != 0
    }

    pub(crate) const fn with_multiplayer_busy_cleared(self) -> Self {
        Self::new(self.register_value & !GBA_SERIAL_MULTIPLAYER_BUSY_MASK)
    }

    pub(crate) const fn with_multiplayer_busy_filled(self) -> Self {
        Self::new(self.register_value | GBA_SERIAL_MULTIPLAYER_BUSY_MASK)
    }

    pub(crate) const fn with_multiplayer_id(
        self,
        multiplayer_device_id: u8,
    ) -> Self {
        let masked_multiplayer_device_id = ((multiplayer_device_id & 0x03) as u16) << GBA_SERIAL_MULTIPLAYER_ID_SHIFT;
        Self::new((self.register_value & !GBA_SERIAL_MULTIPLAYER_ID_MASK) | masked_multiplayer_device_id)
    }

    pub(crate) const fn with_multiplayer_ready_filled(self) -> Self {
        Self::new(self.register_value | GBA_SERIAL_MULTIPLAYER_READY_MASK)
    }

    pub(crate) const fn with_multiplayer_ready(
        self,
        multiplayer_ready: bool,
    ) -> Self {
        if multiplayer_ready {
            self.with_multiplayer_ready_filled()
        } else {
            Self::new(self.register_value & !GBA_SERIAL_MULTIPLAYER_READY_MASK)
        }
    }

    pub(crate) const fn with_multiplayer_slave(
        self,
        multiplayer_slave: bool,
    ) -> Self {
        if multiplayer_slave {
            Self::new(self.register_value | GBA_SERIAL_MULTIPLAYER_SLAVE_MASK)
        } else {
            Self::new(self.register_value & !GBA_SERIAL_MULTIPLAYER_SLAVE_MASK)
        }
    }

    pub(crate) const fn with_normal_serial_in_filled(self) -> Self {
        Self::new(self.register_value | GBA_SERIAL_NORMAL_SERIAL_IN_MASK)
    }

    pub(crate) const fn with_normal_start_filled(self) -> Self {
        Self::new(self.register_value | GBA_SERIAL_NORMAL_START_MASK)
    }

    pub(crate) const fn with_normal_start_cleared(self) -> Self {
        Self::new(self.register_value & !GBA_SERIAL_NORMAL_START_MASK)
    }
}
