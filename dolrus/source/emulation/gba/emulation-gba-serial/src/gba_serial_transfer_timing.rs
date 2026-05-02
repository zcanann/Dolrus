use common_errors::DolrusError;

use crate::GbaSerialMode;

pub fn minimum_guest_start_transfer_cycle_count(
    mode: GbaSerialMode,
    _connected_device_count: u8,
) -> Result<Option<u32>, DolrusError> {
    match mode {
        GbaSerialMode::Normal8 => Ok(Some(64)),
        GbaSerialMode::Normal32 => Ok(Some(256)),
        GbaSerialMode::Multiplayer | GbaSerialMode::Uart | GbaSerialMode::Gpio | GbaSerialMode::JoyBus => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_modes_report_the_fastest_guest_start_transfer_cycles() {
        assert_eq!(minimum_guest_start_transfer_cycle_count(GbaSerialMode::Normal8, 1).unwrap(), Some(64));
        assert_eq!(minimum_guest_start_transfer_cycle_count(GbaSerialMode::Normal32, 1).unwrap(), Some(256));
    }

    #[test]
    fn multiplayer_mode_stays_without_a_guest_start_deadline_until_local_countdown_is_accounted() {
        assert_eq!(minimum_guest_start_transfer_cycle_count(GbaSerialMode::Multiplayer, 3).unwrap(), None);
    }

    #[test]
    fn unsupported_guest_start_modes_have_no_transfer_deadline() {
        assert_eq!(minimum_guest_start_transfer_cycle_count(GbaSerialMode::Uart, 1).unwrap(), None);
        assert_eq!(minimum_guest_start_transfer_cycle_count(GbaSerialMode::Gpio, 1).unwrap(), None);
        assert_eq!(minimum_guest_start_transfer_cycle_count(GbaSerialMode::JoyBus, 1).unwrap(), None);
    }
}
