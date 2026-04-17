use common_errors::DolrusError;

use crate::GbaCartridgeSaveType;
use crate::gba_cartridge_eeprom_save_device::GbaCartridgeEepromSaveDevice;
use crate::gba_cartridge_eeprom_state::GbaCartridgeEepromState;

pub const GBA_CARTRIDGE_SAVE_WINDOW_BYTE_COUNT: usize = 0x0001_0000;

const GBA_FLASH_1M_BYTE_COUNT: usize = 0x0002_0000;
const GBA_FLASH_512_BYTE_COUNT: usize = 0x0001_0000;
const GBA_SRAM_BYTE_COUNT: usize = 0x0000_8000;

const FLASH_BASE_HI: u16 = 0x5555;
const FLASH_BASE_LO: u16 = 0x2AAA;
const FLASH_ERASE_CHIP_COMMAND: u8 = 0x10;
const FLASH_ERASE_COMMAND: u8 = 0x80;
const FLASH_ERASE_SECTOR_COMMAND: u8 = 0x30;
const FLASH_ID_FLASH_1M: u16 = 0x1362;
const FLASH_ID_FLASH_512: u16 = 0x1B32;
const FLASH_ID_MODE_COMMAND: u8 = 0x90;
const FLASH_PROGRAM_COMMAND: u8 = 0xA0;
const FLASH_SECTOR_BYTE_COUNT: usize = 0x0000_1000;
const FLASH_SEQUENCE_CONTINUE_COMMAND: u8 = 0x55;
const FLASH_SEQUENCE_START_COMMAND: u8 = 0xAA;
const FLASH_SWITCH_BANK_COMMAND: u8 = 0xB0;
const FLASH_TERMINATE_COMMAND: u8 = 0xF0;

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
            Some(GbaCartridgeSaveType::Flash512) => Self::Flash(GbaCartridgeFlashSaveDevice::new(GbaCartridgeFlashChipKind::Flash512)),
            Some(GbaCartridgeSaveType::Flash1M) => Self::Flash(GbaCartridgeFlashSaveDevice::new(GbaCartridgeFlashChipKind::Flash1M)),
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

    pub(crate) fn advance_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) {
        if let Self::Eeprom(eeprom_device) = self {
            eeprom_device.advance_cycles(elapsed_cycles);
        }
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
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaCartridgeFlashSaveDevice {
    chip_kind: GbaCartridgeFlashChipKind,
    flash_state: GbaCartridgeFlashState,
    pending_command: GbaCartridgeFlashCommand,
    current_bank_index: usize,
    storage_bytes: Vec<u8>,
}

impl GbaCartridgeFlashSaveDevice {
    fn new(chip_kind: GbaCartridgeFlashChipKind) -> Self {
        Self {
            chip_kind,
            flash_state: GbaCartridgeFlashState::Raw,
            pending_command: GbaCartridgeFlashCommand::None,
            current_bank_index: 0,
            storage_bytes: vec![0xFF; chip_kind.storage_byte_count()],
        }
    }

    fn read_u8(
        &self,
        local_address: u32,
    ) -> u8 {
        let address_in_bank = save_window_offset(local_address, GBA_FLASH_512_BYTE_COUNT);
        if self.pending_command == GbaCartridgeFlashCommand::Id && address_in_bank < 2 {
            return (self.flash_id() >> (address_in_bank * 8)) as u8;
        }

        self.storage_bytes[self.storage_index(address_in_bank)]
    }

    fn write_u8(
        &mut self,
        local_address: u32,
        value: u8,
    ) {
        let address_in_bank = save_window_offset(local_address, GBA_FLASH_512_BYTE_COUNT) as u16;

        match self.flash_state {
            GbaCartridgeFlashState::Raw => match self.pending_command {
                GbaCartridgeFlashCommand::Program => {
                    let storage_index = self.storage_index(address_in_bank as usize);
                    self.storage_bytes[storage_index] = value;
                    self.pending_command = GbaCartridgeFlashCommand::None;
                }
                GbaCartridgeFlashCommand::SwitchBank => {
                    if address_in_bank == 0 && value < 2 {
                        self.switch_bank(value as usize);
                    }
                    self.pending_command = GbaCartridgeFlashCommand::None;
                }
                GbaCartridgeFlashCommand::Erase | GbaCartridgeFlashCommand::Id | GbaCartridgeFlashCommand::None => {
                    if address_in_bank == FLASH_BASE_HI && value == FLASH_SEQUENCE_START_COMMAND {
                        self.flash_state = GbaCartridgeFlashState::Start;
                    }
                }
            },
            GbaCartridgeFlashState::Start => {
                self.flash_state = GbaCartridgeFlashState::Raw;
                if address_in_bank == FLASH_BASE_LO && value == FLASH_SEQUENCE_CONTINUE_COMMAND {
                    self.flash_state = GbaCartridgeFlashState::Continue;
                }
            }
            GbaCartridgeFlashState::Continue => {
                self.flash_state = GbaCartridgeFlashState::Raw;
                if address_in_bank == FLASH_BASE_HI {
                    match self.pending_command {
                        GbaCartridgeFlashCommand::None => match value {
                            FLASH_ERASE_COMMAND => self.pending_command = GbaCartridgeFlashCommand::Erase,
                            FLASH_ID_MODE_COMMAND => self.pending_command = GbaCartridgeFlashCommand::Id,
                            FLASH_PROGRAM_COMMAND => self.pending_command = GbaCartridgeFlashCommand::Program,
                            FLASH_SWITCH_BANK_COMMAND => self.pending_command = GbaCartridgeFlashCommand::SwitchBank,
                            _ => {}
                        },
                        GbaCartridgeFlashCommand::Erase => {
                            if value == FLASH_ERASE_CHIP_COMMAND {
                                self.erase_chip();
                            }
                            self.pending_command = GbaCartridgeFlashCommand::None;
                        }
                        GbaCartridgeFlashCommand::Id => {
                            if value == FLASH_TERMINATE_COMMAND {
                                self.pending_command = GbaCartridgeFlashCommand::None;
                            }
                        }
                        GbaCartridgeFlashCommand::Program | GbaCartridgeFlashCommand::SwitchBank => {
                            self.pending_command = GbaCartridgeFlashCommand::None;
                        }
                    }
                } else if self.pending_command == GbaCartridgeFlashCommand::Erase && value == FLASH_ERASE_SECTOR_COMMAND {
                    self.erase_sector(address_in_bank as usize);
                    self.pending_command = GbaCartridgeFlashCommand::None;
                }
            }
        }
    }

    fn flash_id(&self) -> u16 {
        match self.chip_kind {
            GbaCartridgeFlashChipKind::Flash512 => FLASH_ID_FLASH_512,
            GbaCartridgeFlashChipKind::Flash1M => FLASH_ID_FLASH_1M,
        }
    }

    fn storage_index(
        &self,
        address_in_bank: usize,
    ) -> usize {
        (self.current_bank_index * GBA_FLASH_512_BYTE_COUNT) + address_in_bank
    }

    fn switch_bank(
        &mut self,
        bank_index: usize,
    ) {
        if bank_index > 0 && self.chip_kind == GbaCartridgeFlashChipKind::Flash512 {
            self.chip_kind = GbaCartridgeFlashChipKind::Flash1M;
            self.storage_bytes.resize(GBA_FLASH_1M_BYTE_COUNT, 0xFF);
        }

        let bank_count = self.chip_kind.bank_count();
        self.current_bank_index = bank_index.min(bank_count - 1);
    }

    fn erase_chip(&mut self) {
        let storage_byte_count = self.chip_kind.storage_byte_count();
        self.storage_bytes[..storage_byte_count].fill(0xFF);
    }

    fn erase_sector(
        &mut self,
        address_in_bank: usize,
    ) {
        let sector_start_address = address_in_bank & !(FLASH_SECTOR_BYTE_COUNT - 1);
        let storage_start_index = self.storage_index(sector_start_address);
        let storage_end_index = storage_start_index + FLASH_SECTOR_BYTE_COUNT;

        self.storage_bytes[storage_start_index..storage_end_index].fill(0xFF);
    }

    fn load_storage_bytes(
        &mut self,
        save_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.chip_kind = match save_bytes.len() {
            GBA_FLASH_512_BYTE_COUNT => GbaCartridgeFlashChipKind::Flash512,
            GBA_FLASH_1M_BYTE_COUNT => GbaCartridgeFlashChipKind::Flash1M,
            save_byte_count => {
                return Err(DolrusError::new(format!(
                    "gba cartridge Flash save data must contain either {GBA_FLASH_512_BYTE_COUNT} or {GBA_FLASH_1M_BYTE_COUNT} bytes, but {save_byte_count} were provided"
                )));
            }
        };
        self.flash_state = GbaCartridgeFlashState::Raw;
        self.pending_command = GbaCartridgeFlashCommand::None;
        self.current_bank_index = 0;
        self.storage_bytes = save_bytes.to_vec();
        Ok(())
    }

    fn save_bytes(&self) -> &[u8] {
        &self.storage_bytes
    }

    fn save_type(&self) -> GbaCartridgeSaveType {
        self.chip_kind.save_type()
    }

    fn initialize_region_if_erased(
        &mut self,
        region_start_offset: usize,
        region_byte_count: usize,
        template_bytes: &[u8],
    ) -> bool {
        let Some(region_end_offset) = region_start_offset.checked_add(region_byte_count) else {
            return false;
        };
        if region_end_offset > self.storage_bytes.len() || template_bytes.len() > region_byte_count {
            return false;
        }
        if self.storage_bytes[region_start_offset] != 0xFF {
            return true;
        }

        self.storage_bytes[region_start_offset..region_end_offset].fill(0);
        let template_end_offset = region_start_offset + template_bytes.len();
        self.storage_bytes[region_start_offset..template_end_offset].copy_from_slice(template_bytes);
        true
    }

    fn reset_volatile_state_preserving_storage(&mut self) {
        self.flash_state = GbaCartridgeFlashState::Raw;
        self.pending_command = GbaCartridgeFlashCommand::None;
        self.current_bank_index = 0;
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaCartridgeFlashChipKind {
    Flash512,
    Flash1M,
}

impl GbaCartridgeFlashChipKind {
    const fn bank_count(self) -> usize {
        match self {
            Self::Flash512 => 1,
            Self::Flash1M => 2,
        }
    }

    const fn storage_byte_count(self) -> usize {
        match self {
            Self::Flash512 => GBA_FLASH_512_BYTE_COUNT,
            Self::Flash1M => GBA_FLASH_1M_BYTE_COUNT,
        }
    }

    const fn save_type(self) -> GbaCartridgeSaveType {
        match self {
            Self::Flash512 => GbaCartridgeSaveType::Flash512,
            Self::Flash1M => GbaCartridgeSaveType::Flash1M,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaCartridgeFlashCommand {
    None,
    Erase,
    Id,
    Program,
    SwitchBank,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaCartridgeFlashState {
    Raw,
    Start,
    Continue,
}

fn save_window_offset(
    local_address: u32,
    storage_byte_count: usize,
) -> usize {
    (local_address as usize) % storage_byte_count
}
