use common_errors::DolrusError;

use crate::GbaCartridgeSaveType;
use crate::gba_cartridge_eeprom_save_device::GbaCartridgeEepromSaveDevice;
use crate::gba_cartridge_eeprom_state::GbaCartridgeEepromState;
use crate::gba_cartridge_flash_save_device::GbaCartridgeFlashSaveDevice;

pub const GBA_CARTRIDGE_SAVE_WINDOW_BYTE_COUNT: usize = 0x0001_0000;

const GBA_SRAM_BYTE_COUNT: usize = 0x0000_8000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum GbaCartridgeSaveDevice {
    None,
    Eeprom(GbaCartridgeEepromSaveDevice),
    Flash(GbaCartridgeFlashSaveDevice),
    Sram { storage_bytes: Vec<u8> },
}

impl GbaCartridgeSaveDevice {
    pub(crate) fn from_detected_save_type(detected_save_type: Option<GbaCartridgeSaveType>) -> Self {
        match detected_save_type {
            Some(GbaCartridgeSaveType::Eeprom) => Self::Eeprom(GbaCartridgeEepromSaveDevice::new()),
            Some(GbaCartridgeSaveType::Flash512) => Self::Flash(GbaCartridgeFlashSaveDevice::new_flash512()),
            Some(GbaCartridgeSaveType::Flash1M) => Self::Flash(GbaCartridgeFlashSaveDevice::new_flash1m()),
            Some(GbaCartridgeSaveType::Sram) => Self::Sram {
                storage_bytes: vec![0xFF; GBA_SRAM_BYTE_COUNT],
            },
            None => Self::None,
        }
    }

    pub(crate) fn read_eeprom_halfword(&mut self) -> Option<u16> {
        match self {
            Self::Eeprom(eeprom_device) => Some(eeprom_device.read_halfword()),
            Self::None | Self::Flash(_) | Self::Sram { .. } => None,
        }
    }

    pub(crate) fn read_eeprom_side_effect_free_halfword(&self) -> Option<u16> {
        match self {
            Self::Eeprom(eeprom_device) => eeprom_device.read_side_effect_free_halfword(),
            Self::None | Self::Flash(_) | Self::Sram { .. } => None,
        }
    }

    pub(crate) fn advance_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) -> bool {
        if let Self::Eeprom(eeprom_device) = self {
            return eeprom_device.advance_cycles(elapsed_cycles);
        }

        false
    }

    pub(crate) fn write_eeprom_halfword(
        &mut self,
        value: u16,
        remaining_transfer_unit_count: u32,
    ) -> bool {
        if matches!(self, Self::None) {
            *self = Self::Eeprom(GbaCartridgeEepromSaveDevice::new());
        }

        match self {
            Self::Eeprom(eeprom_device) => {
                eeprom_device.write_halfword(value, remaining_transfer_unit_count);
                true
            }
            Self::None | Self::Flash(_) | Self::Sram { .. } => false,
        }
    }

    pub(crate) fn read_u8(
        &self,
        local_address: u32,
    ) -> u8 {
        match self {
            Self::None | Self::Eeprom(_) => 0xFF,
            Self::Flash(flash_device) => flash_device.read_u8(local_address),
            Self::Sram { storage_bytes } => storage_bytes[save_window_offset(local_address, GBA_SRAM_BYTE_COUNT)],
        }
    }

    pub(crate) fn write_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) {
        match self {
            Self::None | Self::Eeprom(_) => {}
            Self::Flash(flash_device) => flash_device.write_u8(local_address, value),
            Self::Sram { storage_bytes } => {
                let storage_index = save_window_offset(local_address, GBA_SRAM_BYTE_COUNT);
                storage_bytes[storage_index] = value;
            }
        }
    }

    pub(crate) fn load_bytes(
        &mut self,
        save_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        let inferred_save_type = GbaCartridgeSaveType::from_save_byte_count(save_bytes.len()).ok_or_else(|| {
            DolrusError::new(format!(
                "gba cartridge save data length {} bytes does not match supported SRAM/Flash/EEPROM sizes",
                save_bytes.len()
            ))
        })?;

        if let Some(current_save_type) = self.save_type() {
            if !current_save_type.can_load_save_type(inferred_save_type) {
                return Err(DolrusError::new(format!(
                    "gba cartridge save data length {} bytes is incompatible with detected {:?} save storage",
                    save_bytes.len(),
                    current_save_type
                )));
            }
        } else {
            *self = Self::from_detected_save_type(Some(inferred_save_type));
        }

        match self {
            Self::None => Err(DolrusError::new("gba cartridge save data could not provision a save device")),
            Self::Eeprom(eeprom_device) => eeprom_device.load_storage_bytes(save_bytes),
            Self::Flash(flash_device) => flash_device.load_storage_bytes(save_bytes),
            Self::Sram { storage_bytes } => {
                if save_bytes.len() != GBA_SRAM_BYTE_COUNT {
                    return Err(DolrusError::new(format!(
                        "gba cartridge SRAM save data must contain {GBA_SRAM_BYTE_COUNT} bytes, but {} were provided",
                        save_bytes.len()
                    )));
                }

                storage_bytes.clear();
                storage_bytes.extend_from_slice(save_bytes);
                Ok(())
            }
        }
    }

    pub(crate) fn save_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::None => None,
            Self::Eeprom(eeprom_device) => Some(eeprom_device.storage_bytes()),
            Self::Flash(flash_device) => Some(flash_device.save_bytes()),
            Self::Sram { storage_bytes } => Some(storage_bytes),
        }
    }

    pub(crate) fn save_type(&self) -> Option<GbaCartridgeSaveType> {
        match self {
            Self::None => None,
            Self::Eeprom(_) => Some(GbaCartridgeSaveType::Eeprom),
            Self::Flash(flash_device) => Some(flash_device.save_type()),
            Self::Sram { .. } => Some(GbaCartridgeSaveType::Sram),
        }
    }

    pub(crate) fn eeprom_state(&self) -> Option<GbaCartridgeEepromState> {
        match self {
            Self::Eeprom(eeprom_device) => Some(eeprom_device.state()),
            Self::None | Self::Flash(_) | Self::Sram { .. } => None,
        }
    }

    pub(crate) fn initialize_flash_region_if_erased(
        &mut self,
        region_start_offset: usize,
        region_byte_count: usize,
        template_bytes: &[u8],
    ) -> bool {
        let Self::Flash(flash_device) = self else {
            return false;
        };

        flash_device.initialize_region_if_erased(region_start_offset, region_byte_count, template_bytes)
    }

    pub(crate) fn reset_volatile_state_preserving_storage(&mut self) {
        match self {
            Self::None | Self::Sram { .. } => {}
            Self::Eeprom(eeprom_device) => eeprom_device.reset_volatile_state_preserving_storage(),
            Self::Flash(flash_device) => flash_device.reset_volatile_state_preserving_storage(),
        }
    }

    pub(crate) fn force_eeprom_settle_remaining_cycles_for_testing(
        &mut self,
        settle_remaining_cycles: u32,
    ) -> bool {
        let Self::Eeprom(eeprom_device) = self else {
            return false;
        };

        eeprom_device.force_settle_remaining_cycles_for_testing(settle_remaining_cycles);
        true
    }
}

fn save_window_offset(
    local_address: u32,
    storage_byte_count: usize,
) -> usize {
    (local_address as usize) % storage_byte_count
}
