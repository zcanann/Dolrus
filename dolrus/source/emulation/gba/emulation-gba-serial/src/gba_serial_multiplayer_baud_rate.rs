use common_errors::DolrusError;

const GBA_SERIAL_MAX_CONNECTED_DEVICE_COUNT: u8 = 3;
const GBA_SERIAL_MULTIPLAYER_TRANSFER_CYCLES: [[u32; 4]; 4] = [
    [31_976, 63_427, 94_884, 125_829],
    [8_378, 16_241, 24_104, 31_457],
    [5_750, 10_998, 16_241, 20_972],
    [3_140, 5_755, 8_376, 10_486],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaSerialMultiplayerBaudRate {
    Baud9600,
    Baud38400,
    Baud57600,
    Baud115200,
}

impl GbaSerialMultiplayerBaudRate {
    pub(crate) const fn from_control_bits(control_bits: u16) -> Self {
        match control_bits & 0x0003 {
            0 => Self::Baud9600,
            1 => Self::Baud38400,
            2 => Self::Baud57600,
            _ => Self::Baud115200,
        }
    }

    pub(crate) fn transfer_cycles_for_connected_device_count(
        self,
        connected_device_count: u8,
    ) -> Result<u32, DolrusError> {
        if connected_device_count > GBA_SERIAL_MAX_CONNECTED_DEVICE_COUNT {
            return Err(DolrusError::new(format!(
                "gba serial connected device count {connected_device_count} exceeds the 0..=3 hardware-supported range"
            )));
        }

        Ok(GBA_SERIAL_MULTIPLAYER_TRANSFER_CYCLES[self.index()][usize::from(connected_device_count)])
    }

    const fn index(self) -> usize {
        match self {
            Self::Baud9600 => 0,
            Self::Baud38400 => 1,
            Self::Baud57600 => 2,
            Self::Baud115200 => 3,
        }
    }
}
