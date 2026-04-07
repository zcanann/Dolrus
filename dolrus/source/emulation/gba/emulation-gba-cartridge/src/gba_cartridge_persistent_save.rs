use common_errors::DolrusError;

use crate::GbaCartridgeSaveType;

pub(crate) const GBA_CARTRIDGE_RTC_TRAILER_BYTE_COUNT: usize = 16;

const GBA_RTC_SECOND_CYCLE_COUNT: u64 = 16_777_216;
const FLASH_GBX_INVALID_RTC_CONTROL_VALUE: u8 = 0x01;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeRtcPersistentState {
    restored_control: Option<u8>,
    time_bytes: [u8; 7],
    subsecond_cycle_remainder: u32,
}

impl GbaCartridgeRtcPersistentState {
    pub(crate) const fn new(
        restored_control: Option<u8>,
        time_bytes: [u8; 7],
        subsecond_cycle_remainder: u32,
    ) -> Self {
        Self {
            restored_control,
            time_bytes,
            subsecond_cycle_remainder,
        }
    }

    pub(crate) const fn restored_control(&self) -> Option<u8> {
        self.restored_control
    }

    pub(crate) const fn time_bytes(&self) -> [u8; 7] {
        self.time_bytes
    }

    pub(crate) const fn subsecond_cycle_remainder(&self) -> u32 {
        self.subsecond_cycle_remainder
    }
}

pub(crate) fn split_persistent_save_bytes(
    persistent_save_bytes: &[u8],
    rtc_backed_gpio_enabled: bool,
) -> Result<(&[u8], Option<GbaCartridgeRtcPersistentState>), DolrusError> {
    if !rtc_backed_gpio_enabled || persistent_save_bytes.len() < GBA_CARTRIDGE_RTC_TRAILER_BYTE_COUNT {
        return Ok((persistent_save_bytes, None));
    }

    let rtc_trailer_start_offset = persistent_save_bytes.len() - GBA_CARTRIDGE_RTC_TRAILER_BYTE_COUNT;
    let save_byte_count = rtc_trailer_start_offset;
    if GbaCartridgeSaveType::from_save_byte_count(save_byte_count).is_none() {
        return Ok((persistent_save_bytes, None));
    }

    let mut time_bytes = [0; 7];
    time_bytes.copy_from_slice(&persistent_save_bytes[save_byte_count..save_byte_count + 7]);
    let saved_control = persistent_save_bytes[save_byte_count + 7];
    let mut saved_subsecond_cycle_remainder_bytes = [0; 8];
    saved_subsecond_cycle_remainder_bytes.copy_from_slice(&persistent_save_bytes[save_byte_count + 8..persistent_save_bytes.len()]);
    let saved_subsecond_cycle_remainder = u64::from_le_bytes(saved_subsecond_cycle_remainder_bytes);

    let rtc_persistent_state = GbaCartridgeRtcPersistentState::new(
        (saved_control != FLASH_GBX_INVALID_RTC_CONTROL_VALUE).then_some(saved_control),
        time_bytes,
        normalize_subsecond_cycle_remainder(saved_subsecond_cycle_remainder),
    );

    Ok((&persistent_save_bytes[..save_byte_count], Some(rtc_persistent_state)))
}

pub(crate) fn build_persistent_save_bytes(
    save_bytes: &[u8],
    rtc_persistent_state: Option<GbaCartridgeRtcPersistentState>,
) -> Vec<u8> {
    let Some(rtc_persistent_state) = rtc_persistent_state else {
        return save_bytes.to_vec();
    };

    // The RTC trailer layout follows mGBA's 16-byte save suffix shape, but the trailing u64 stores
    // Dolrus's deterministic subsecond cycle remainder instead of a wall-clock latch timestamp.
    let mut persistent_save_bytes = Vec::with_capacity(save_bytes.len() + GBA_CARTRIDGE_RTC_TRAILER_BYTE_COUNT);
    persistent_save_bytes.extend_from_slice(save_bytes);
    persistent_save_bytes.extend_from_slice(&rtc_persistent_state.time_bytes());
    persistent_save_bytes.push(rtc_persistent_state.restored_control().unwrap_or(0x40));
    persistent_save_bytes.extend_from_slice(&u64::from(rtc_persistent_state.subsecond_cycle_remainder()).to_le_bytes());
    persistent_save_bytes
}

fn normalize_subsecond_cycle_remainder(saved_subsecond_cycle_remainder: u64) -> u32 {
    if saved_subsecond_cycle_remainder < GBA_RTC_SECOND_CYCLE_COUNT {
        return saved_subsecond_cycle_remainder as u32;
    }

    0
}
