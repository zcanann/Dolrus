mod addressing;
mod joybus_status;

use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_common_bus::{AddressRange, AddressTranslation, BusDevice, BusDeviceHandle, MappedBus};
use emulation_gba_cartridge::{
    GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GBA_CARTRIDGE_SAVE_WINDOW_BYTE_COUNT, GbaCartridge, GbaCartridgeEReaderScanStatus, GbaCartridgeEepromState,
    GbaCartridgeGamePakInterruptRequest, GbaCartridgeHeader, GbaCartridgeRomLoadPlan, GbaCartridgeSaveType,
};
use emulation_gba_firmware::{GbaFirmware, GbaFirmwareImageKind};
use emulation_gba_io::{
    GBA_IO_ADDRESSABLE_WINDOW_BYTE_COUNT, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_DMA0SAD_LO_OFFSET, GBA_IO_REGISTER_DMA3CNT_HI_OFFSET,
    GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET,
    GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_TM1CNT_HI_OFFSET, GBA_IO_REGISTER_TM2CNT_HI_OFFSET, GBA_IO_REGISTER_TM3CNT_HI_OFFSET,
    GBA_IO_REGISTER_VCOUNT_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET, GbaDisplayControl, GbaIoRegisterBank,
};

use self::addressing::{
    io_local_address, is_bios_address, is_game_pak_rom2_ex_address, is_game_pak_save_address, is_io_address, is_oam_address, is_palette_ram_address,
    is_unmapped_low_memory_address, is_vram_address, normalize_bus_address, object_attribute_address, offset_address,
    translate_game_pak_cartridge_local_address, video_ram_address,
};
use self::joybus_status::{touches_joybus_receive_register_window, touches_joybus_transmit_register_window};
use crate::gba_detached_memory::GbaDetachedMemory;
use crate::gba_dma_memory_view::GbaDmaMemoryView;
use crate::gba_memory_device::GbaMemoryDevice;
use crate::gba_memory_region::{GbaMemoryRegion, GbaMemoryWritePolicy};
use crate::gba_video_ram::GbaVideoRam;
use crate::gba_vram_access_policy;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMemoryMapDirectSafeLoadSurface {
    Ewram { local_address: u32 },
    GamePakEepromStatusHalfword,
    GamePakSave { cartridge_local_address: u32 },
    IoByte { local_address: u16 },
    IoSoundPsgMixControlByte { local_address: u16 },
    IoSoundPsgMixControlHalfword,
    IoDispstatHalfword,
    IoDmaHalfword { local_address: u16 },
    IoDmaWord { local_address: u16 },
    IoIeHalfword,
    IoIfHalfword,
    IoImeHalfword,
    IoKeyinputHalfword,
    IoTimerControlHalfword { local_address: u16 },
    IoVcountHalfword,
    IoWaitcntHalfword,
    Iwram { local_address: u32 },
    Oam { local_address: u32 },
    Palette { local_address: u32 },
    Rom { cartridge_local_address: u32 },
    Vram { address: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMemoryMapDirectSafeStoreSurface {
    Ewram { local_address: u32 },
    Iwram { local_address: u32 },
    Oam { address: u32 },
    Palette { address: u32 },
    Vram { address: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMemoryMapDirectSafeBulkFillSurface {
    Ewram { local_address: u32 },
    Iwram { local_address: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMemoryMapDirectSafeBulkCopySourceSurface {
    Ewram { local_address: u32 },
    Iwram { local_address: u32 },
    Rom { cartridge_local_address: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaMemoryMapDirectSafeBulkCopyDestinationSurface {
    Ewram { local_address: u32 },
    Iwram { local_address: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMemoryMapDirectSafeBulkCopySurface {
    source: GbaMemoryMapDirectSafeBulkCopySourceSurface,
    destination: GbaMemoryMapDirectSafeBulkCopyDestinationSurface,
}

impl GbaMemoryMapDirectSafeBulkCopySurface {
    pub const fn new(
        source: GbaMemoryMapDirectSafeBulkCopySourceSurface,
        destination: GbaMemoryMapDirectSafeBulkCopyDestinationSurface,
    ) -> Self {
        Self { source, destination }
    }

    pub const fn source(self) -> GbaMemoryMapDirectSafeBulkCopySourceSurface {
        self.source
    }

    pub const fn destination(self) -> GbaMemoryMapDirectSafeBulkCopyDestinationSurface {
        self.destination
    }
}

const GBA_BIOS_START_ADDRESS: u32 = 0x0000_0000;
const GBA_BIOS_END_ADDRESS: u32 = 0x0000_3FFF;

const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_EWRAM_END_ADDRESS: u32 = 0x02FF_FFFF;
const GBA_EWRAM_BYTE_COUNT: usize = 0x0004_0000;
const GBA_EWRAM_LOCAL_MASK: u32 = GBA_EWRAM_BYTE_COUNT as u32 - 1;

const GBA_IWRAM_START_ADDRESS: u32 = 0x0300_0000;
const GBA_IWRAM_END_ADDRESS: u32 = 0x03FF_FFFF;
const GBA_IWRAM_BYTE_COUNT: usize = 0x0000_8000;
const GBA_IWRAM_LOCAL_MASK: u32 = GBA_IWRAM_BYTE_COUNT as u32 - 1;

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_END_ADDRESS: u32 = 0x0400_FFFF;
const GBA_JOYBUS_RECEIVE_STATUS_MASK: u16 = 0x0002;
const GBA_JOYBUS_TRANSFER_PENDING_STATUS_MASK: u16 = 0x0008;

const GBA_PALETTE_RAM_START_ADDRESS: u32 = 0x0500_0000;
const GBA_PALETTE_RAM_END_ADDRESS: u32 = 0x05FF_FFFF;
const GBA_PALETTE_RAM_BYTE_COUNT: usize = 0x0000_0400;
const GBA_PALETTE_RAM_LOCAL_MASK: u32 = GBA_PALETTE_RAM_BYTE_COUNT as u32 - 1;
const GBA_PALETTE_RAM_ENTRY_COUNT: usize = GBA_PALETTE_RAM_BYTE_COUNT / 2;

const GBA_VRAM_START_ADDRESS: u32 = 0x0600_0000;
const GBA_VRAM_END_ADDRESS: u32 = 0x06FF_FFFF;
const GBA_VRAM_LOCAL_WINDOW_MASK: u32 = 0x0001_FFFF;

const GBA_OAM_START_ADDRESS: u32 = 0x0700_0000;
const GBA_OAM_END_ADDRESS: u32 = 0x07FF_FFFF;
const GBA_OAM_BYTE_COUNT: usize = 0x0000_0400;
const GBA_OAM_LOCAL_MASK: u32 = GBA_OAM_BYTE_COUNT as u32 - 1;

const GBA_GAME_PAK_ROM0_START_ADDRESS: u32 = 0x0800_0000;
const GBA_GAME_PAK_ROM0_END_ADDRESS: u32 = 0x09FF_FFFF;
const GBA_GAME_PAK_ROM1_START_ADDRESS: u32 = 0x0A00_0000;
const GBA_GAME_PAK_ROM1_END_ADDRESS: u32 = 0x0BFF_FFFF;
const GBA_GAME_PAK_ROM2_START_ADDRESS: u32 = 0x0C00_0000;
const GBA_GAME_PAK_ROM2_END_ADDRESS: u32 = 0x0CFF_FFFF;
const GBA_GAME_PAK_ROM2_EX_START_ADDRESS: u32 = 0x0D00_0000;
const GBA_GAME_PAK_ROM2_EX_END_ADDRESS: u32 = 0x0DFF_FFFF;
const GBA_GAME_PAK_SAVE_START_ADDRESS: u32 = 0x0E00_0000;
const GBA_GAME_PAK_SAVE_END_ADDRESS: u32 = 0x0FFF_FFFF;

#[derive(Debug)]
pub struct GbaMemoryMap {
    mapped_bus: MappedBus<GbaMemoryDevice>,
    firmware_handle: BusDeviceHandle,
    ewram_handle: BusDeviceHandle,
    iwram_handle: BusDeviceHandle,
    io_register_bank_handle: BusDeviceHandle,
    palette_ram_handle: BusDeviceHandle,
    vram_handle: BusDeviceHandle,
    oam_handle: BusDeviceHandle,
    cartridge_handle: BusDeviceHandle,
    cartridge_rom_loaded: bool,
}

impl GbaMemoryMap {
    pub fn new() -> Result<Self, DolrusError> {
        let mut mapped_bus = MappedBus::default();
        let firmware_handle = mapped_bus.insert_device(GbaMemoryDevice::Firmware(GbaFirmware::new()));
        let cartridge_handle = mapped_bus.insert_device(GbaMemoryDevice::Cartridge(GbaCartridge::new()));
        let ewram_handle = mapped_bus.insert_device(GbaMemoryDevice::MemoryRegion(GbaMemoryRegion::new(
            "ewram",
            GBA_EWRAM_BYTE_COUNT,
            GbaMemoryWritePolicy::Writable,
        )));
        let iwram_handle = mapped_bus.insert_device(GbaMemoryDevice::MemoryRegion(GbaMemoryRegion::new(
            "iwram",
            GBA_IWRAM_BYTE_COUNT,
            GbaMemoryWritePolicy::Writable,
        )));
        let io_register_bank_handle = mapped_bus.insert_device(GbaMemoryDevice::IoRegisterBank(GbaIoRegisterBank::new()));
        let palette_ram_handle = mapped_bus.insert_device(GbaMemoryDevice::MemoryRegion(GbaMemoryRegion::new(
            "palette RAM",
            GBA_PALETTE_RAM_BYTE_COUNT,
            GbaMemoryWritePolicy::Writable,
        )));
        let vram_handle = mapped_bus.insert_device(GbaMemoryDevice::VideoRam(GbaVideoRam::new()));
        let oam_handle = mapped_bus.insert_device(GbaMemoryDevice::MemoryRegion(GbaMemoryRegion::new(
            "object attribute memory",
            GBA_OAM_BYTE_COUNT,
            GbaMemoryWritePolicy::Writable,
        )));

        mapped_bus.register_mapping(firmware_handle, AddressRange::new(GBA_BIOS_START_ADDRESS, GBA_BIOS_END_ADDRESS)?)?;
        mapped_bus.register_mapping_with_translation(
            ewram_handle,
            AddressRange::new(GBA_EWRAM_START_ADDRESS, GBA_EWRAM_END_ADDRESS)?,
            AddressTranslation::new(0, GBA_EWRAM_BYTE_COUNT as u64)?,
        )?;
        mapped_bus.register_mapping_with_translation(
            iwram_handle,
            AddressRange::new(GBA_IWRAM_START_ADDRESS, GBA_IWRAM_END_ADDRESS)?,
            AddressTranslation::new(0, GBA_IWRAM_BYTE_COUNT as u64)?,
        )?;
        mapped_bus.register_mapping(io_register_bank_handle, AddressRange::new(GBA_IO_START_ADDRESS, GBA_IO_END_ADDRESS)?)?;
        mapped_bus.register_mapping_with_translation(
            palette_ram_handle,
            AddressRange::new(GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_END_ADDRESS)?,
            AddressTranslation::new(0, GBA_PALETTE_RAM_BYTE_COUNT as u64)?,
        )?;
        mapped_bus.register_mapping(vram_handle, AddressRange::new(GBA_VRAM_START_ADDRESS, GBA_VRAM_END_ADDRESS)?)?;
        mapped_bus.register_mapping_with_translation(
            oam_handle,
            AddressRange::new(GBA_OAM_START_ADDRESS, GBA_OAM_END_ADDRESS)?,
            AddressTranslation::new(0, GBA_OAM_BYTE_COUNT as u64)?,
        )?;
        let cartridge_translation = AddressTranslation::new(0, GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u64)?;
        mapped_bus.register_mapping_with_translation(
            cartridge_handle,
            AddressRange::new(GBA_GAME_PAK_ROM0_START_ADDRESS, GBA_GAME_PAK_ROM0_END_ADDRESS)?,
            cartridge_translation,
        )?;
        mapped_bus.register_mapping_with_translation(
            cartridge_handle,
            AddressRange::new(GBA_GAME_PAK_ROM1_START_ADDRESS, GBA_GAME_PAK_ROM1_END_ADDRESS)?,
            cartridge_translation,
        )?;
        mapped_bus.register_mapping_with_translation(
            cartridge_handle,
            AddressRange::new(GBA_GAME_PAK_ROM2_START_ADDRESS, GBA_GAME_PAK_ROM2_END_ADDRESS)?,
            cartridge_translation,
        )?;
        mapped_bus.register_mapping_with_translation(
            cartridge_handle,
            AddressRange::new(GBA_GAME_PAK_ROM2_EX_START_ADDRESS, GBA_GAME_PAK_ROM2_EX_END_ADDRESS)?,
            cartridge_translation,
        )?;
        mapped_bus.register_mapping_with_translation(
            cartridge_handle,
            AddressRange::new(GBA_GAME_PAK_SAVE_START_ADDRESS, GBA_GAME_PAK_SAVE_END_ADDRESS)?,
            AddressTranslation::new(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32, GBA_CARTRIDGE_SAVE_WINDOW_BYTE_COUNT as u64)?,
        )?;

        Ok(Self {
            mapped_bus,
            firmware_handle,
            ewram_handle,
            iwram_handle,
            io_register_bank_handle,
            palette_ram_handle,
            vram_handle,
            oam_handle,
            cartridge_handle,
            cartridge_rom_loaded: false,
        })
    }

    pub fn load_bios_bytes(
        &mut self,
        bios_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        let firmware = self.firmware_mut()?;

        firmware.load_bios_bytes(bios_bytes)
    }

    pub fn latch_bios_sequential_prefetch_word(
        &mut self,
        instruction_address: u32,
        instruction_width_bytes: u32,
    ) -> Result<(), DolrusError> {
        self.firmware_mut()?
            .latch_sequential_prefetch_word(instruction_address, instruction_width_bytes)
    }

    pub fn load_cartridge_rom_bytes(
        &mut self,
        rom_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.cartridge_mut()?.load_rom_bytes(rom_bytes)?;
        self.cartridge_rom_loaded = true;
        Ok(())
    }

    pub fn load_cartridge_rom_plan(
        &mut self,
        rom_load_plan: &GbaCartridgeRomLoadPlan,
    ) -> Result<(), DolrusError> {
        self.cartridge_mut()?.load_rom_plan(rom_load_plan)?;
        self.cartridge_rom_loaded = true;
        Ok(())
    }

    pub fn replace_cartridge_rom_bytes_preserving_hardware_state_for_testing(
        &mut self,
        rom_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.cartridge_mut()?
            .replace_rom_bytes_preserving_hardware_state_for_testing(rom_bytes)?;
        self.cartridge_rom_loaded = true;
        Ok(())
    }

    pub fn latch_hle_software_interrupt_bios_prefetch_word(&mut self) -> Result<(), DolrusError> {
        self.firmware_mut()?
            .latch_hle_software_interrupt_prefetch_word();
        Ok(())
    }

    pub fn latch_bios_prefetch_word(
        &mut self,
        bios_prefetch_word: u32,
    ) -> Result<(), DolrusError> {
        self.firmware_mut()?.latch_prefetch_word(bios_prefetch_word);
        Ok(())
    }

    pub fn load_cartridge_save_bytes(
        &mut self,
        save_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.load_save_bytes(save_bytes)
    }

    pub fn advance_cartridge_cycles(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<bool, DolrusError> {
        Ok(self.cartridge_mut()?.advance_cycles(elapsed_cycles))
    }

    pub fn reset_cartridge_volatile_hardware_state_preserving_media(&mut self) -> Result<(), DolrusError> {
        self.cartridge_mut()?
            .reset_volatile_hardware_state_preserving_media();
        Ok(())
    }

    pub fn provision_cartridge_save_type(
        &mut self,
        provisioned_save_type: Option<GbaCartridgeSaveType>,
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.provision_save_type(provisioned_save_type)
    }

    pub fn provision_cartridge_rtc_backed_gpio(
        &mut self,
        rtc_backed_gpio_enabled: bool,
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.provision_rtc_backed_gpio(rtc_backed_gpio_enabled)
    }

    pub fn provision_cartridge_light_sensor(
        &mut self,
        light_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.provision_light_sensor(light_sensor_enabled)
    }

    pub fn provision_cartridge_gyro_sensor(
        &mut self,
        gyro_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.provision_gyro_sensor(gyro_sensor_enabled)
    }

    pub fn provision_cartridge_rumble(
        &mut self,
        rumble_enabled: bool,
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.provision_rumble(rumble_enabled)
    }

    pub fn provision_cartridge_e_reader(
        &mut self,
        e_reader_enabled: bool,
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.provision_e_reader(e_reader_enabled)
    }

    pub fn provision_cartridge_tilt_sensor(
        &mut self,
        tilt_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.provision_tilt_sensor(tilt_sensor_enabled)
    }

    pub fn set_cartridge_light_sensor_luminance_level(
        &mut self,
        luminance_level: u8,
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.set_light_sensor_luminance_level(luminance_level)
    }

    pub fn set_cartridge_gyro_sensor_sample(
        &mut self,
        sample: u16,
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.set_gyro_sensor_sample(sample)
    }

    pub fn set_cartridge_tilt_sensor_sample_levels(
        &mut self,
        x_sample: u16,
        y_sample: u16,
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.set_tilt_sensor_sample_levels(x_sample, y_sample)
    }

    pub fn queue_cartridge_e_reader_scan_card_bytes(
        &mut self,
        scan_card_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        let cartridge = self.cartridge_mut()?;

        cartridge.queue_e_reader_scan_card_bytes(scan_card_bytes)
    }

    pub fn cartridge_queued_e_reader_scan_card_count(&self) -> Result<usize, DolrusError> {
        Ok(self.cartridge()?.queued_e_reader_scan_card_count())
    }

    pub fn cartridge_e_reader_scan_status(&self) -> Result<Option<GbaCartridgeEReaderScanStatus>, DolrusError> {
        Ok(self.cartridge()?.e_reader_scan_status())
    }

    pub fn set_cartridge_e_reader_scan_enabled(
        &mut self,
        scan_enabled: bool,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        self.cartridge_mut()?.set_e_reader_scan_enabled(scan_enabled)
    }

    pub fn set_cartridge_e_reader_scan_height(
        &mut self,
        configured_scan_height: u16,
    ) -> Result<(), DolrusError> {
        self.cartridge_mut()?
            .set_e_reader_scan_height(configured_scan_height)
    }

    pub fn advance_cartridge_e_reader_scanline(&mut self) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        self.cartridge_mut()?.advance_e_reader_scanline()
    }

    pub fn reset_cartridge_e_reader(&mut self) -> Result<(), DolrusError> {
        self.cartridge_mut()?.reset_e_reader()
    }

    pub fn bios_loaded(&self) -> Result<bool, DolrusError> {
        Ok(self.firmware()?.bios_loaded())
    }

    pub fn bios_checksum(&self) -> Result<Option<u32>, DolrusError> {
        Ok(self.firmware()?.bios_checksum())
    }

    pub fn bios_image_kind(&self) -> Result<Option<GbaFirmwareImageKind>, DolrusError> {
        Ok(self.firmware()?.bios_image_kind())
    }

    pub const fn cartridge_rom_loaded(&self) -> bool {
        self.cartridge_rom_loaded
    }

    pub fn common_visible_rom_local_address(
        &self,
        address: u32,
    ) -> Option<u32> {
        let address = normalize_bus_address(address);
        if !matches!(address >> 24, 0x08..=0x0C) || !self.cartridge_rom_loaded {
            return None;
        }

        translate_game_pak_cartridge_local_address(address)
    }

    pub fn direct_safe_word_load_surface(
        &self,
        address: u32,
    ) -> Result<Option<GbaMemoryMapDirectSafeLoadSurface>, DolrusError> {
        self.direct_safe_load_surface(address, Arm7tdmiMemoryAccessWidth::Word)
    }

    pub fn direct_safe_load_surface(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<Option<GbaMemoryMapDirectSafeLoadSurface>, DolrusError> {
        let aligned_address = access_width.aligned_address(normalize_bus_address(address));
        match aligned_address >> 24 {
            0x02 => Ok(Some(GbaMemoryMapDirectSafeLoadSurface::Ewram {
                local_address: mirrored_local_address_with_mask(aligned_address, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_LOCAL_MASK),
            })),
            0x03 => Ok(Some(GbaMemoryMapDirectSafeLoadSurface::Iwram {
                local_address: mirrored_local_address_with_mask(aligned_address, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_LOCAL_MASK),
            })),
            0x04 => match access_width {
                Arm7tdmiMemoryAccessWidth::Byte => Ok(direct_safe_sound_psg_mix_control_register_byte_local_address(aligned_address)
                    .map(|local_address| GbaMemoryMapDirectSafeLoadSurface::IoSoundPsgMixControlByte { local_address })
                    .or_else(|| {
                        direct_safe_io_register_byte_local_address(aligned_address)
                            .map(|local_address| GbaMemoryMapDirectSafeLoadSurface::IoByte { local_address })
                    })),
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(direct_safe_dma_register_halfword_local_address(aligned_address)
                    .map(|local_address| GbaMemoryMapDirectSafeLoadSurface::IoDmaHalfword { local_address })
                    .or_else(|| {
                        if aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET) {
                            Some(GbaMemoryMapDirectSafeLoadSurface::IoDispstatHalfword)
                        } else if aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_VCOUNT_OFFSET) {
                            Some(GbaMemoryMapDirectSafeLoadSurface::IoVcountHalfword)
                        } else if aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET) {
                            Some(GbaMemoryMapDirectSafeLoadSurface::IoWaitcntHalfword)
                        } else if aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET) {
                            Some(GbaMemoryMapDirectSafeLoadSurface::IoIeHalfword)
                        } else if aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET) {
                            Some(GbaMemoryMapDirectSafeLoadSurface::IoIfHalfword)
                        } else if aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET) {
                            Some(GbaMemoryMapDirectSafeLoadSurface::IoImeHalfword)
                        } else if aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET) {
                            Some(GbaMemoryMapDirectSafeLoadSurface::IoKeyinputHalfword)
                        } else if aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET) {
                            Some(GbaMemoryMapDirectSafeLoadSurface::IoSoundPsgMixControlHalfword)
                        } else {
                            direct_safe_timer_control_register_halfword_local_address(aligned_address)
                                .map(|local_address| GbaMemoryMapDirectSafeLoadSurface::IoTimerControlHalfword { local_address })
                        }
                    })),
                Arm7tdmiMemoryAccessWidth::Word => Ok(direct_safe_dma_register_word_local_address(aligned_address)
                    .map(|local_address| GbaMemoryMapDirectSafeLoadSurface::IoDmaWord { local_address })),
            },
            0x05 => Ok(Some(GbaMemoryMapDirectSafeLoadSurface::Palette {
                local_address: mirrored_local_address_with_mask(aligned_address, GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_LOCAL_MASK),
            })),
            0x06 => Ok(Some(GbaMemoryMapDirectSafeLoadSurface::Vram { address: aligned_address })),
            0x07 => Ok(Some(GbaMemoryMapDirectSafeLoadSurface::Oam {
                local_address: mirrored_local_address_with_mask(aligned_address, GBA_OAM_START_ADDRESS, GBA_OAM_LOCAL_MASK),
            })),
            0x08..=0x0C => {
                let Some(cartridge_local_address) = self.common_visible_rom_local_address(aligned_address) else {
                    return Ok(None);
                };
                match access_width {
                    Arm7tdmiMemoryAccessWidth::Byte => {
                        if self
                            .cartridge()?
                            .read_common_case_rom_byte(cartridge_local_address)
                            .is_none()
                        {
                            return Ok(None);
                        }
                    }
                    Arm7tdmiMemoryAccessWidth::Word => {
                        if self
                            .cartridge()?
                            .read_common_case_rom_word_aligned(cartridge_local_address)
                            .is_none()
                        {
                            return Ok(None);
                        }
                    }
                    Arm7tdmiMemoryAccessWidth::Halfword => {
                        if self
                            .cartridge()?
                            .read_common_case_rom_halfword_aligned(cartridge_local_address)
                            .is_none()
                        {
                            return Ok(None);
                        }
                    }
                }

                Ok(Some(GbaMemoryMapDirectSafeLoadSurface::Rom { cartridge_local_address }))
            }
            0x0D => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(self
                    .cartridge()?
                    .read_eeprom_side_effect_free_halfword()
                    .map(|_| GbaMemoryMapDirectSafeLoadSurface::GamePakEepromStatusHalfword)),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => Ok(None),
            },
            0x0E => {
                let Some(cartridge_local_address) = translate_game_pak_cartridge_local_address(aligned_address) else {
                    return Ok(None);
                };

                Ok(Some(GbaMemoryMapDirectSafeLoadSurface::GamePakSave { cartridge_local_address }))
            }
            _ => Ok(None),
        }
    }

    pub fn direct_safe_word_store_surface(
        &self,
        address: u32,
    ) -> Option<GbaMemoryMapDirectSafeStoreSurface> {
        self.direct_safe_store_surface(address, Arm7tdmiMemoryAccessWidth::Word)
    }

    pub fn direct_safe_store_surface(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Option<GbaMemoryMapDirectSafeStoreSurface> {
        let aligned_address = access_width.aligned_address(normalize_bus_address(address));
        match aligned_address >> 24 {
            0x02 => Some(GbaMemoryMapDirectSafeStoreSurface::Ewram {
                local_address: mirrored_local_address_with_mask(aligned_address, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_LOCAL_MASK),
            }),
            0x03 => Some(GbaMemoryMapDirectSafeStoreSurface::Iwram {
                local_address: mirrored_local_address_with_mask(aligned_address, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_LOCAL_MASK),
            }),
            0x05 => Some(GbaMemoryMapDirectSafeStoreSurface::Palette { address: aligned_address }),
            0x06 => Some(GbaMemoryMapDirectSafeStoreSurface::Vram { address: aligned_address }),
            0x07 => Some(GbaMemoryMapDirectSafeStoreSurface::Oam { address: aligned_address }),
            _ => None,
        }
    }

    pub fn direct_safe_bulk_fill_surface(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        transfer_count: u32,
    ) -> Option<GbaMemoryMapDirectSafeBulkFillSurface> {
        let transfer_byte_count = transfer_byte_count(access_width, transfer_count)?;
        let aligned_address = access_width.aligned_address(normalize_bus_address(address));
        match aligned_address >> 24 {
            0x02 => direct_safe_bulk_fill_local_address(
                aligned_address,
                GBA_EWRAM_START_ADDRESS,
                GBA_EWRAM_LOCAL_MASK,
                GBA_EWRAM_BYTE_COUNT,
                transfer_byte_count,
            )
            .map(|local_address| GbaMemoryMapDirectSafeBulkFillSurface::Ewram { local_address }),
            0x03 => direct_safe_bulk_fill_local_address(
                aligned_address,
                GBA_IWRAM_START_ADDRESS,
                GBA_IWRAM_LOCAL_MASK,
                GBA_IWRAM_BYTE_COUNT,
                transfer_byte_count,
            )
            .map(|local_address| GbaMemoryMapDirectSafeBulkFillSurface::Iwram { local_address }),
            _ => None,
        }
    }

    pub fn direct_safe_bulk_copy_surface(
        &self,
        source_address: u32,
        destination_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        transfer_count: u32,
    ) -> Option<GbaMemoryMapDirectSafeBulkCopySurface> {
        let transfer_byte_count = transfer_byte_count(access_width, transfer_count)?;
        let transfer_byte_count_usize = usize::try_from(transfer_byte_count).ok()?;
        let aligned_source_address = access_width.aligned_address(normalize_bus_address(source_address));
        let source = match aligned_source_address >> 24 {
            0x02 => direct_safe_bulk_copy_local_address(
                aligned_source_address,
                GBA_EWRAM_START_ADDRESS,
                GBA_EWRAM_LOCAL_MASK,
                GBA_EWRAM_BYTE_COUNT,
                transfer_byte_count,
            )
            .map(|local_address| GbaMemoryMapDirectSafeBulkCopySourceSurface::Ewram { local_address }),
            0x03 => direct_safe_bulk_copy_local_address(
                aligned_source_address,
                GBA_IWRAM_START_ADDRESS,
                GBA_IWRAM_LOCAL_MASK,
                GBA_IWRAM_BYTE_COUNT,
                transfer_byte_count,
            )
            .map(|local_address| GbaMemoryMapDirectSafeBulkCopySourceSurface::Iwram { local_address }),
            0x08..=0x0C => {
                let cartridge_local_address = self.common_visible_rom_local_address(aligned_source_address)?;
                self.cartridge()
                    .ok()?
                    .read_common_case_rom_bytes(cartridge_local_address, transfer_byte_count_usize)?;
                Some(GbaMemoryMapDirectSafeBulkCopySourceSurface::Rom { cartridge_local_address })
            }
            _ => None,
        }?;
        let aligned_destination_address = access_width.aligned_address(normalize_bus_address(destination_address));
        let destination = match aligned_destination_address >> 24 {
            0x02 => direct_safe_bulk_copy_local_address(
                aligned_destination_address,
                GBA_EWRAM_START_ADDRESS,
                GBA_EWRAM_LOCAL_MASK,
                GBA_EWRAM_BYTE_COUNT,
                transfer_byte_count,
            )
            .map(|local_address| GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Ewram { local_address }),
            0x03 => direct_safe_bulk_copy_local_address(
                aligned_destination_address,
                GBA_IWRAM_START_ADDRESS,
                GBA_IWRAM_LOCAL_MASK,
                GBA_IWRAM_BYTE_COUNT,
                transfer_byte_count,
            )
            .map(|local_address| GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Iwram { local_address }),
            _ => None,
        }?;
        if direct_safe_bulk_copy_surface_has_partial_overlap(source, destination, transfer_byte_count) {
            return None;
        }

        Some(GbaMemoryMapDirectSafeBulkCopySurface::new(source, destination))
    }

    pub fn load_direct_safe_word(
        &self,
        surface: GbaMemoryMapDirectSafeLoadSurface,
    ) -> Result<u32, DolrusError> {
        self.load_direct_safe_value(surface, Arm7tdmiMemoryAccessWidth::Word)
    }

    pub fn load_direct_safe_value(
        &self,
        surface: GbaMemoryMapDirectSafeLoadSurface,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        match surface {
            GbaMemoryMapDirectSafeLoadSurface::Ewram { local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Word => self.ewram()?.read_local_word_aligned(local_address),
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(self.ewram()?.read_local_halfword_aligned(local_address)?)),
                Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(self.ewram()?.read_u8(local_address)?)),
            },
            GbaMemoryMapDirectSafeLoadSurface::GamePakEepromStatusHalfword => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => self
                    .cartridge()?
                    .read_eeprom_side_effect_free_halfword()
                    .map(u32::from)
                    .ok_or_else(|| DolrusError::new("GBA memory map direct-safe EEPROM status surface was no longer side-effect-free")),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => Err(DolrusError::new(
                    "GBA memory map direct-safe EEPROM status surface only supports halfword loads",
                )),
            },
            GbaMemoryMapDirectSafeLoadSurface::GamePakSave { cartridge_local_address } => {
                let loaded_byte = u32::from(self.cartridge()?.read_u8(cartridge_local_address)?);
                let duplicated_value = match access_width {
                    Arm7tdmiMemoryAccessWidth::Byte => loaded_byte,
                    Arm7tdmiMemoryAccessWidth::Halfword => loaded_byte | (loaded_byte << 8),
                    Arm7tdmiMemoryAccessWidth::Word => loaded_byte | (loaded_byte << 8) | (loaded_byte << 16) | (loaded_byte << 24),
                };
                Ok(access_width.apply_load_rotation(cartridge_local_address, duplicated_value))
            }
            GbaMemoryMapDirectSafeLoadSurface::Iwram { local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Word => self.iwram()?.read_local_word_aligned(local_address),
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(self.iwram()?.read_local_halfword_aligned(local_address)?)),
                Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(self.iwram()?.read_u8(local_address)?)),
            },
            GbaMemoryMapDirectSafeLoadSurface::Oam { local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Word => self
                    .object_attribute_memory()?
                    .read_local_word_aligned(local_address),
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(
                    self.object_attribute_memory()?
                        .read_local_halfword_aligned(local_address)?,
                )),
                Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(self.object_attribute_memory()?.read_u8(local_address)?)),
            },
            GbaMemoryMapDirectSafeLoadSurface::Palette { local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Word => self.read_palette_local_word_mirrored(local_address),
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(self.palette_ram()?.read_local_halfword_aligned(local_address)?)),
                Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(self.palette_ram()?.read_u8(local_address)?)),
            },
            GbaMemoryMapDirectSafeLoadSurface::IoByte { local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(self.io_register_bank()?.read_local_byte_fast(local_address))),
                Arm7tdmiMemoryAccessWidth::Halfword | Arm7tdmiMemoryAccessWidth::Word => {
                    Err(DolrusError::new("GBA memory map direct-safe IO byte surface only supports byte loads"))
                }
            },
            GbaMemoryMapDirectSafeLoadSurface::IoSoundPsgMixControlByte { local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(self.io_register_bank()?.read_local_byte_fast(local_address))),
                Arm7tdmiMemoryAccessWidth::Halfword | Arm7tdmiMemoryAccessWidth::Word => Err(DolrusError::new(
                    "GBA memory map direct-safe PSG mix control byte surface only supports byte loads",
                )),
            },
            GbaMemoryMapDirectSafeLoadSurface::IoDispstatHalfword => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(
                    self.io_register_bank()?
                        .read_local_halfword_fast(GBA_IO_REGISTER_DISPSTAT_OFFSET),
                )),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => {
                    Err(DolrusError::new("GBA memory map direct-safe DISPSTAT surface only supports halfword loads"))
                }
            },
            GbaMemoryMapDirectSafeLoadSurface::IoSoundPsgMixControlHalfword => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(
                    self.io_register_bank()?
                        .read_local_halfword_fast(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET),
                )),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => Err(DolrusError::new(
                    "GBA memory map direct-safe PSG mix control surface only supports halfword loads",
                )),
            },
            GbaMemoryMapDirectSafeLoadSurface::IoDmaHalfword { local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(self.io_register_bank()?.read_local_halfword_fast(local_address))),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => {
                    Err(DolrusError::new("GBA memory map direct-safe DMA surface only supports halfword loads"))
                }
            },
            GbaMemoryMapDirectSafeLoadSurface::IoDmaWord { local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Word => {
                    let register_bank = self.io_register_bank()?;
                    let lower_halfword = register_bank.read_local_halfword_fast(local_address);
                    let upper_halfword = register_bank.read_local_halfword_fast(local_address + 2);
                    Ok(u32::from_le_bytes([
                        lower_halfword as u8,
                        (lower_halfword >> 8) as u8,
                        upper_halfword as u8,
                        (upper_halfword >> 8) as u8,
                    ]))
                }
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Halfword => {
                    Err(DolrusError::new("GBA memory map direct-safe DMA word surface only supports word loads"))
                }
            },
            GbaMemoryMapDirectSafeLoadSurface::IoIeHalfword => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(
                    self.io_register_bank()?
                        .read_local_halfword_fast(GBA_IO_REGISTER_IE_OFFSET),
                )),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => {
                    Err(DolrusError::new("GBA memory map direct-safe IE surface only supports halfword loads"))
                }
            },
            GbaMemoryMapDirectSafeLoadSurface::IoIfHalfword => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(
                    self.io_register_bank()?
                        .read_local_halfword_fast(GBA_IO_REGISTER_IF_OFFSET),
                )),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => {
                    Err(DolrusError::new("GBA memory map direct-safe IF surface only supports halfword loads"))
                }
            },
            GbaMemoryMapDirectSafeLoadSurface::IoImeHalfword => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(
                    self.io_register_bank()?
                        .read_local_halfword_fast(GBA_IO_REGISTER_IME_OFFSET),
                )),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => {
                    Err(DolrusError::new("GBA memory map direct-safe IME surface only supports halfword loads"))
                }
            },
            GbaMemoryMapDirectSafeLoadSurface::IoKeyinputHalfword => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(
                    self.io_register_bank()?
                        .read_local_halfword_fast(GBA_IO_REGISTER_KEYINPUT_OFFSET),
                )),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => {
                    Err(DolrusError::new("GBA memory map direct-safe KEYINPUT surface only supports halfword loads"))
                }
            },
            GbaMemoryMapDirectSafeLoadSurface::IoTimerControlHalfword { local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(self.io_register_bank()?.read_local_halfword_fast(local_address))),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => Err(DolrusError::new(
                    "GBA memory map direct-safe timer control surface only supports halfword loads",
                )),
            },
            GbaMemoryMapDirectSafeLoadSurface::IoVcountHalfword => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(
                    self.io_register_bank()?
                        .read_local_halfword_fast(GBA_IO_REGISTER_VCOUNT_OFFSET),
                )),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => {
                    Err(DolrusError::new("GBA memory map direct-safe VCOUNT surface only supports halfword loads"))
                }
            },
            GbaMemoryMapDirectSafeLoadSurface::IoWaitcntHalfword => match access_width {
                Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(
                    self.io_register_bank()?
                        .read_local_halfword_fast(GBA_IO_REGISTER_WAITCNT_OFFSET),
                )),
                Arm7tdmiMemoryAccessWidth::Byte | Arm7tdmiMemoryAccessWidth::Word => {
                    Err(DolrusError::new("GBA memory map direct-safe WAITCNT surface only supports halfword loads"))
                }
            },
            GbaMemoryMapDirectSafeLoadSurface::Rom { cartridge_local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Byte => self
                    .cartridge()?
                    .read_common_case_rom_byte(cartridge_local_address)
                    .map(u32::from)
                    .ok_or_else(|| DolrusError::new("GBA memory map direct-safe ROM byte surface was no longer readable")),
                Arm7tdmiMemoryAccessWidth::Word => self
                    .cartridge()?
                    .read_common_case_rom_word_aligned(cartridge_local_address)
                    .ok_or_else(|| DolrusError::new("GBA memory map direct-safe ROM word surface was no longer readable")),
                Arm7tdmiMemoryAccessWidth::Halfword => self
                    .cartridge()?
                    .read_common_case_rom_halfword_aligned(cartridge_local_address)
                    .map(u32::from)
                    .ok_or_else(|| DolrusError::new("GBA memory map direct-safe ROM halfword surface was no longer readable")),
            },
            GbaMemoryMapDirectSafeLoadSurface::Vram { address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Word => {
                    if self.vram_reads_as_zero(address)? {
                        return Ok(0);
                    }
                    self.video_ram()?
                        .read_local_word_aligned(mirrored_local_address(address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1))
                }
                Arm7tdmiMemoryAccessWidth::Halfword => {
                    if self.vram_reads_as_zero(address)? {
                        return Ok(0);
                    }
                    Ok(u32::from(
                        self.video_ram()?
                            .read_local_halfword_aligned(mirrored_local_address(address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1))?,
                    ))
                }
                Arm7tdmiMemoryAccessWidth::Byte => {
                    if self.vram_reads_as_zero(address)? {
                        return Ok(0);
                    }
                    Ok(u32::from(self.video_ram()?.read_u8(mirrored_local_address(
                        address,
                        GBA_VRAM_START_ADDRESS,
                        GBA_VRAM_LOCAL_WINDOW_MASK + 1,
                    ))?))
                }
            },
        }
    }

    pub fn store_direct_safe_word(
        &mut self,
        surface: GbaMemoryMapDirectSafeStoreSurface,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store_direct_safe_value(surface, Arm7tdmiMemoryAccessWidth::Word, value)
    }

    pub fn store_direct_safe_value(
        &mut self,
        surface: GbaMemoryMapDirectSafeStoreSurface,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        match surface {
            GbaMemoryMapDirectSafeStoreSurface::Ewram { local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Word => self.ewram_mut()?.write_local_word_aligned(local_address, value),
                Arm7tdmiMemoryAccessWidth::Halfword => self
                    .ewram_mut()?
                    .write_local_halfword_aligned(local_address, value as u16),
                Arm7tdmiMemoryAccessWidth::Byte => self.ewram_mut()?.write_u8(local_address, value as u8),
            },
            GbaMemoryMapDirectSafeStoreSurface::Iwram { local_address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Word => self.iwram_mut()?.write_local_word_aligned(local_address, value),
                Arm7tdmiMemoryAccessWidth::Halfword => self
                    .iwram_mut()?
                    .write_local_halfword_aligned(local_address, value as u16),
                Arm7tdmiMemoryAccessWidth::Byte => self.iwram_mut()?.write_u8(local_address, value as u8),
            },
            GbaMemoryMapDirectSafeStoreSurface::Oam { address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Word => self
                    .object_attribute_memory_mut()?
                    .write_local_word_aligned(mirrored_local_address_with_mask(address, GBA_OAM_START_ADDRESS, GBA_OAM_LOCAL_MASK), value),
                Arm7tdmiMemoryAccessWidth::Halfword => self
                    .object_attribute_memory_mut()?
                    .write_local_halfword_aligned(
                        mirrored_local_address_with_mask(address, GBA_OAM_START_ADDRESS, GBA_OAM_LOCAL_MASK),
                        value as u16,
                    ),
                Arm7tdmiMemoryAccessWidth::Byte => Ok(()),
            },
            GbaMemoryMapDirectSafeStoreSurface::Palette { address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Word => self.write_palette_local_word_mirrored(
                    mirrored_local_address_with_mask(address, GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_LOCAL_MASK),
                    value,
                ),
                Arm7tdmiMemoryAccessWidth::Halfword => self.palette_ram_mut()?.write_local_halfword_aligned(
                    mirrored_local_address_with_mask(address, GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_LOCAL_MASK),
                    value as u16,
                ),
                Arm7tdmiMemoryAccessWidth::Byte => self.write_repeated_byte_to_aligned_halfword(address, value as u8),
            },
            GbaMemoryMapDirectSafeStoreSurface::Vram { address } => match access_width {
                Arm7tdmiMemoryAccessWidth::Word => {
                    if !self.vram_aligned_store_is_writable(address)? {
                        return Ok(());
                    }
                    self.video_ram_mut()?
                        .write_local_word_aligned(mirrored_local_address(address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1), value)
                }
                Arm7tdmiMemoryAccessWidth::Halfword => {
                    if !self.vram_aligned_store_is_writable(address)? {
                        return Ok(());
                    }
                    self.video_ram_mut()?.write_local_halfword_aligned(
                        mirrored_local_address(address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1),
                        value as u16,
                    )
                }
                Arm7tdmiMemoryAccessWidth::Byte => {
                    if !self.vram_byte_store_is_writable(address)? {
                        return Ok(());
                    }
                    self.write_repeated_byte_to_aligned_halfword(address, value as u8)
                }
            },
        }
    }

    pub fn fill_direct_safe_bulk_value(
        &mut self,
        surface: GbaMemoryMapDirectSafeBulkFillSurface,
        access_width: Arm7tdmiMemoryAccessWidth,
        transfer_count: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        let repeat_count =
            usize::try_from(transfer_count).map_err(|_| DolrusError::new("GBA memory map direct-safe bulk fill transfer count exceeded host usize"))?;
        let value_bytes = value.to_le_bytes();
        let pattern = match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => &value_bytes[..1],
            Arm7tdmiMemoryAccessWidth::Halfword => &value_bytes[..2],
            Arm7tdmiMemoryAccessWidth::Word => &value_bytes[..4],
        };
        match surface {
            GbaMemoryMapDirectSafeBulkFillSurface::Ewram { local_address } => self
                .ewram_mut()?
                .fill_local_pattern(local_address, pattern, repeat_count),
            GbaMemoryMapDirectSafeBulkFillSurface::Iwram { local_address } => self
                .iwram_mut()?
                .fill_local_pattern(local_address, pattern, repeat_count),
        }
    }

    pub fn copy_direct_safe_bulk_value(
        &mut self,
        surface: GbaMemoryMapDirectSafeBulkCopySurface,
        access_width: Arm7tdmiMemoryAccessWidth,
        transfer_count: u32,
    ) -> Result<(), DolrusError> {
        let transfer_byte_count =
            transfer_byte_count(access_width, transfer_count).ok_or_else(|| DolrusError::new("GBA memory map direct-safe bulk copy byte count overflowed"))?;
        let byte_count =
            usize::try_from(transfer_byte_count).map_err(|_| DolrusError::new("GBA memory map direct-safe bulk copy byte count exceeded host usize"))?;
        let bytes = match surface.source() {
            GbaMemoryMapDirectSafeBulkCopySourceSurface::Ewram { local_address } => self
                .ewram()?
                .read_local_bytes_to_vec(local_address, byte_count)?,
            GbaMemoryMapDirectSafeBulkCopySourceSurface::Iwram { local_address } => self
                .iwram()?
                .read_local_bytes_to_vec(local_address, byte_count)?,
            GbaMemoryMapDirectSafeBulkCopySourceSurface::Rom { cartridge_local_address } => self
                .cartridge()?
                .read_common_case_rom_bytes(cartridge_local_address, byte_count)
                .ok_or_else(|| DolrusError::new("GBA memory map direct-safe bulk copy ROM source is no longer common-case visible ROM"))?
                .to_vec(),
        };
        match surface.destination() {
            GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Ewram { local_address } => self.ewram_mut()?.write_local_bytes(local_address, &bytes),
            GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Iwram { local_address } => self.iwram_mut()?.write_local_bytes(local_address, &bytes),
        }
    }

    fn copy_common_case_rom_bytes_to_memory_region_without_allocation(
        &mut self,
        destination_handle: BusDeviceHandle,
        missing_destination_message: &'static str,
        cartridge_local_address: u32,
        destination_local_address: u32,
        byte_count: usize,
    ) -> Result<(), DolrusError> {
        let cartridge_handle = self.cartridge_handle;
        self.mapped_bus
            .with_detached_device_view_mut(destination_handle, |destination_device, detached_bus| {
                let cartridge = detached_bus
                    .device(cartridge_handle)
                    .and_then(GbaMemoryDevice::as_cartridge)
                    .ok_or_else(|| DolrusError::new("gba cartridge handle is missing from the GBA memory map"))?;
                let bytes = cartridge
                    .read_common_case_rom_bytes(cartridge_local_address, byte_count)
                    .ok_or_else(|| DolrusError::new("GBA memory map direct-safe bulk copy ROM source is no longer common-case visible ROM"))?;
                let destination = destination_device
                    .as_memory_region_mut()
                    .ok_or_else(|| DolrusError::new(missing_destination_message))?;

                destination.write_local_bytes(destination_local_address, bytes)
            })
    }

    fn copy_memory_region_bytes_to_memory_region_without_allocation(
        &mut self,
        source_handle: BusDeviceHandle,
        missing_source_message: &'static str,
        source_local_address: u32,
        destination_handle: BusDeviceHandle,
        missing_destination_message: &'static str,
        destination_local_address: u32,
        byte_count: usize,
    ) -> Result<(), DolrusError> {
        self.mapped_bus
            .with_detached_device_view_mut(destination_handle, |destination_device, detached_bus| {
                let source = detached_bus
                    .device(source_handle)
                    .and_then(GbaMemoryDevice::as_memory_region)
                    .ok_or_else(|| DolrusError::new(missing_source_message))?;
                let bytes = source.read_local_bytes(source_local_address, byte_count)?;
                let destination = destination_device
                    .as_memory_region_mut()
                    .ok_or_else(|| DolrusError::new(missing_destination_message))?;

                destination.write_local_bytes(destination_local_address, bytes)
            })
    }

    pub fn copy_direct_safe_bulk_value_without_allocation(
        &mut self,
        surface: GbaMemoryMapDirectSafeBulkCopySurface,
        access_width: Arm7tdmiMemoryAccessWidth,
        transfer_count: u32,
    ) -> Result<(), DolrusError> {
        let transfer_byte_count =
            transfer_byte_count(access_width, transfer_count).ok_or_else(|| DolrusError::new("GBA memory map direct-safe bulk copy byte count overflowed"))?;
        let byte_count =
            usize::try_from(transfer_byte_count).map_err(|_| DolrusError::new("GBA memory map direct-safe bulk copy byte count exceeded host usize"))?;
        match (surface.source(), surface.destination()) {
            (
                GbaMemoryMapDirectSafeBulkCopySourceSurface::Ewram {
                    local_address: source_local_address,
                },
                GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Ewram {
                    local_address: destination_local_address,
                },
            ) => {
                self.ewram_mut()?
                    .copy_local_bytes_within(source_local_address, destination_local_address, byte_count)?;
                Ok(())
            }
            (
                GbaMemoryMapDirectSafeBulkCopySourceSurface::Iwram {
                    local_address: source_local_address,
                },
                GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Iwram {
                    local_address: destination_local_address,
                },
            ) => {
                self.iwram_mut()?
                    .copy_local_bytes_within(source_local_address, destination_local_address, byte_count)?;
                Ok(())
            }
            (
                GbaMemoryMapDirectSafeBulkCopySourceSurface::Ewram {
                    local_address: source_local_address,
                },
                GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Iwram {
                    local_address: destination_local_address,
                },
            ) => {
                self.copy_memory_region_bytes_to_memory_region_without_allocation(
                    self.ewram_handle,
                    "gba EWRAM handle is missing from the GBA memory map",
                    source_local_address,
                    self.iwram_handle,
                    "gba IWRAM handle is missing from the GBA memory map",
                    destination_local_address,
                    byte_count,
                )?;
                Ok(())
            }
            (
                GbaMemoryMapDirectSafeBulkCopySourceSurface::Iwram {
                    local_address: source_local_address,
                },
                GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Ewram {
                    local_address: destination_local_address,
                },
            ) => {
                self.copy_memory_region_bytes_to_memory_region_without_allocation(
                    self.iwram_handle,
                    "gba IWRAM handle is missing from the GBA memory map",
                    source_local_address,
                    self.ewram_handle,
                    "gba EWRAM handle is missing from the GBA memory map",
                    destination_local_address,
                    byte_count,
                )?;
                Ok(())
            }
            (
                GbaMemoryMapDirectSafeBulkCopySourceSurface::Rom { cartridge_local_address },
                GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Ewram {
                    local_address: destination_local_address,
                },
            ) => {
                self.copy_common_case_rom_bytes_to_memory_region_without_allocation(
                    self.ewram_handle,
                    "gba EWRAM handle is missing from the GBA memory map",
                    cartridge_local_address,
                    destination_local_address,
                    byte_count,
                )?;
                Ok(())
            }
            (
                GbaMemoryMapDirectSafeBulkCopySourceSurface::Rom { cartridge_local_address },
                GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Iwram {
                    local_address: destination_local_address,
                },
            ) => {
                self.copy_common_case_rom_bytes_to_memory_region_without_allocation(
                    self.iwram_handle,
                    "gba IWRAM handle is missing from the GBA memory map",
                    cartridge_local_address,
                    destination_local_address,
                    byte_count,
                )?;
                Ok(())
            }
        }
    }

    pub fn load_direct_safe_bulk_copy_last_word(
        &self,
        surface: GbaMemoryMapDirectSafeBulkCopySurface,
        transfer_byte_count: u32,
    ) -> Result<u32, DolrusError> {
        let last_word_offset = transfer_byte_count
            .checked_sub(4)
            .ok_or_else(|| DolrusError::new("GBA memory map direct-safe bulk copy last word requires at least one word"))?;
        match surface.source() {
            GbaMemoryMapDirectSafeBulkCopySourceSurface::Ewram { local_address } => self
                .ewram()?
                .read_local_word_aligned(local_address.wrapping_add(last_word_offset)),
            GbaMemoryMapDirectSafeBulkCopySourceSurface::Iwram { local_address } => self
                .iwram()?
                .read_local_word_aligned(local_address.wrapping_add(last_word_offset)),
            GbaMemoryMapDirectSafeBulkCopySourceSurface::Rom { cartridge_local_address } => {
                let last_word_local_address = cartridge_local_address.wrapping_add(last_word_offset);
                let last_word_bytes = self
                    .cartridge()?
                    .read_common_case_rom_bytes(last_word_local_address, 4)
                    .ok_or_else(|| DolrusError::new("GBA memory map direct-safe bulk copy ROM source is no longer common-case visible ROM"))?;
                Ok(u32::from_le_bytes([
                    last_word_bytes[0],
                    last_word_bytes[1],
                    last_word_bytes[2],
                    last_word_bytes[3],
                ]))
            }
        }
    }

    pub fn opcode_prefetch_requires_materialized_bits(
        &self,
        instruction_address: u32,
    ) -> bool {
        let instruction_address = normalize_bus_address(instruction_address);
        if is_bios_address(instruction_address) {
            return false;
        }
        if is_game_pak_save_address(instruction_address) || is_game_pak_rom2_ex_address(instruction_address) {
            return true;
        }
        if translate_game_pak_cartridge_local_address(instruction_address).is_some() {
            return !self.cartridge_rom_loaded;
        }

        true
    }

    pub fn cartridge_header(&self) -> Result<Option<GbaCartridgeHeader>, DolrusError> {
        Ok(self.cartridge()?.header().cloned())
    }

    pub fn cartridge_detected_save_type(&self) -> Result<Option<GbaCartridgeSaveType>, DolrusError> {
        Ok(self.cartridge()?.detected_save_type())
    }

    pub fn cartridge_detected_rtc_gpio(&self) -> Result<bool, DolrusError> {
        Ok(self.cartridge()?.detected_rtc_gpio())
    }

    pub fn cartridge_pristine_rom_byte_count(&self) -> Result<Option<usize>, DolrusError> {
        if !self.cartridge_rom_loaded {
            return Ok(None);
        }

        let cartridge = self.cartridge()?;
        Ok(Some(cartridge.pristine_rom_byte_count()))
    }

    pub fn cartridge_visible_rom_byte_count(&self) -> Result<Option<usize>, DolrusError> {
        if !self.cartridge_rom_loaded {
            return Ok(None);
        }

        let cartridge = self.cartridge()?;
        Ok(Some(cartridge.visible_rom_byte_count()))
    }

    pub fn cartridge_visible_rom_bytes(&self) -> Result<Option<&[u8]>, DolrusError> {
        if !self.cartridge_rom_loaded {
            return Ok(None);
        }

        let cartridge = self.cartridge()?;
        Ok(Some(cartridge.visible_rom_bytes()))
    }

    pub fn cartridge_loaded_save_byte_count(&self) -> Result<Option<usize>, DolrusError> {
        if !self.cartridge_rom_loaded {
            return Ok(None);
        }

        let cartridge = self.cartridge()?;
        Ok(cartridge.loaded_save_byte_count())
    }

    pub fn cartridge_save_bytes(&self) -> Result<Option<Vec<u8>>, DolrusError> {
        Ok(self.cartridge()?.save_bytes())
    }

    pub fn cartridge_provisioned_save_type(&self) -> Result<Option<GbaCartridgeSaveType>, DolrusError> {
        Ok(self.cartridge()?.provisioned_save_type())
    }

    pub fn cartridge_eeprom_state(&self) -> Result<Option<GbaCartridgeEepromState>, DolrusError> {
        Ok(self.cartridge()?.eeprom_state())
    }

    pub fn cartridge_provisioned_rtc_gpio(&self) -> Result<bool, DolrusError> {
        Ok(self.cartridge()?.provisioned_rtc_gpio())
    }

    pub fn cartridge_provisioned_e_reader(&self) -> Result<bool, DolrusError> {
        Ok(self.cartridge()?.provisioned_e_reader())
    }

    pub fn cartridge_provisioned_light_sensor(&self) -> Result<bool, DolrusError> {
        Ok(self.cartridge()?.provisioned_light_sensor())
    }

    pub fn cartridge_provisioned_gyro_sensor(&self) -> Result<bool, DolrusError> {
        Ok(self.cartridge()?.provisioned_gyro_sensor())
    }

    pub fn cartridge_provisioned_rumble(&self) -> Result<bool, DolrusError> {
        Ok(self.cartridge()?.provisioned_rumble())
    }

    pub fn cartridge_provisioned_tilt_sensor(&self) -> Result<bool, DolrusError> {
        Ok(self.cartridge()?.provisioned_tilt_sensor())
    }

    pub fn cartridge_rumble_active(&self) -> Result<bool, DolrusError> {
        Ok(self.cartridge()?.rumble_active())
    }

    pub fn cartridge_light_sensor_luminance_level(&self) -> Result<Option<u8>, DolrusError> {
        Ok(self.cartridge()?.light_sensor_luminance_level())
    }

    pub fn cartridge_gyro_sensor_sample(&self) -> Result<Option<u16>, DolrusError> {
        Ok(self.cartridge()?.gyro_sensor_sample())
    }

    pub fn cartridge_rtc_control(&self) -> Result<Option<u8>, DolrusError> {
        Ok(self.cartridge()?.rtc_control())
    }

    pub fn cartridge_rtc_time_bytes(&self) -> Result<Option<[u8; 7]>, DolrusError> {
        Ok(self.cartridge()?.rtc_time_bytes())
    }

    pub fn cartridge_gpio_control_register_value(&self) -> Result<Option<u8>, DolrusError> {
        Ok(self.cartridge()?.gpio_control_register_value())
    }

    pub fn cartridge_gpio_direction_register_value(&self) -> Result<Option<u8>, DolrusError> {
        Ok(self.cartridge()?.gpio_direction_register_value())
    }

    pub fn cartridge_gpio_data_register_value(&self) -> Result<Option<u8>, DolrusError> {
        Ok(self.cartridge()?.gpio_data_register_value())
    }

    pub fn cartridge_tilt_sensor_sample_levels(&self) -> Result<Option<(u16, u16)>, DolrusError> {
        Ok(self.cartridge()?.tilt_sensor_sample_levels())
    }

    pub fn force_cartridge_eeprom_settle_remaining_cycles_for_testing(
        &mut self,
        settle_remaining_cycles: u32,
    ) -> Result<(), DolrusError> {
        self.cartridge_mut()?
            .force_eeprom_settle_remaining_cycles_for_testing(settle_remaining_cycles)
    }

    pub fn load_cpu_visible_bios_value(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        cpu_executing_in_bios: bool,
    ) -> Result<u32, DolrusError> {
        let address = normalize_bus_address(address);
        let firmware = self.firmware()?;

        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(firmware.read_cpu_visible_u8(address, cpu_executing_in_bios)?)),
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let aligned_address = access_width.aligned_address(address);
                let loaded_value = u32::from(firmware.read_cpu_visible_halfword_aligned(aligned_address, cpu_executing_in_bios)?);
                Ok(access_width.apply_load_rotation(address, loaded_value))
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let aligned_address = access_width.aligned_address(address);
                let loaded_value = firmware.read_cpu_visible_word_aligned(aligned_address, cpu_executing_in_bios)?;
                Ok(access_width.apply_load_rotation(address, loaded_value))
            }
        }
    }

    pub fn load_sequential_fetch_opcode_bits(
        &mut self,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        let instruction_address = normalize_bus_address(instruction_address);
        if is_game_pak_save_address(instruction_address) {
            return self.load_game_pak_save_value(instruction_address, access_width);
        }
        if is_bios_address(instruction_address) {
            return self.load_cpu_visible_bios_value(instruction_address, access_width, true);
        }
        if !is_game_pak_rom2_ex_address(instruction_address)
            && let Some(cartridge_local_address) = translate_game_pak_cartridge_local_address(instruction_address)
        {
            let cartridge = self.cartridge()?;
            match access_width {
                Arm7tdmiMemoryAccessWidth::Word => {
                    if let Some(opcode_bits) = cartridge.read_common_case_rom_word_aligned(cartridge_local_address) {
                        return Ok(opcode_bits);
                    }
                }
                Arm7tdmiMemoryAccessWidth::Halfword => {
                    if let Some(opcode_bits) = cartridge.read_common_case_rom_halfword_aligned(cartridge_local_address) {
                        return Ok(u32::from(opcode_bits));
                    }
                }
                Arm7tdmiMemoryAccessWidth::Byte => {}
            }
        }

        match access_width {
            Arm7tdmiMemoryAccessWidth::Word => self.load_word_aligned(instruction_address),
            Arm7tdmiMemoryAccessWidth::Halfword => Ok(u32::from(self.load_halfword_aligned(instruction_address)?)),
            Arm7tdmiMemoryAccessWidth::Byte => self.load_byte_value(instruction_address),
        }
    }

    pub fn load_common_mapped_value(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        let address = normalize_bus_address(address);
        match access_width {
            Arm7tdmiMemoryAccessWidth::Word => {
                let aligned_address = access_width.aligned_address(address);
                let loaded_value = self.read_mapped_word_aligned_fast(aligned_address)?;
                Ok(access_width.apply_load_rotation(address, loaded_value))
            }
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let aligned_address = access_width.aligned_address(address);
                let loaded_value = u32::from(self.read_mapped_halfword_aligned_fast(aligned_address)?);
                Ok(access_width.apply_load_rotation(address, loaded_value))
            }
            Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(self.read_mapped_u8_fast(address)?)),
        }
    }

    pub fn load_common_visible_rom_value(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        let address = normalize_bus_address(address);
        let Some(cartridge_local_address) = self.common_visible_rom_local_address(address) else {
            return Err(DolrusError::new(format!(
                "gba common visible ROM address 0x{address:08X} does not map into the Game Pak ROM window"
            )));
        };
        self.load_common_visible_rom_value_for_local_address(cartridge_local_address, access_width)
    }

    pub fn load_common_visible_rom_value_for_local_address(
        &self,
        cartridge_local_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        let cartridge = self.cartridge()?;
        match access_width {
            Arm7tdmiMemoryAccessWidth::Word => {
                if let Some(loaded_value) = cartridge.read_common_case_rom_word_aligned(cartridge_local_address) {
                    return Ok(loaded_value);
                }
                cartridge.read_rom_word_aligned(cartridge_local_address)
            }
            Arm7tdmiMemoryAccessWidth::Halfword => {
                if let Some(loaded_value) = cartridge.read_common_case_rom_halfword_aligned(cartridge_local_address) {
                    return Ok(u32::from(loaded_value));
                }
                Ok(u32::from(cartridge.read_rom_halfword_aligned(cartridge_local_address)?))
            }
            Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(cartridge.read_u8(cartridge_local_address)?)),
        }
    }

    pub fn load_common_mapped_opcode_bits(
        &self,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        self.load_common_mapped_value(instruction_address, access_width)
    }

    pub fn load_common_visible_rom_opcode_bits(
        &self,
        instruction_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        self.load_common_visible_rom_value(instruction_address, access_width)
    }

    pub fn load_common_visible_rom_opcode_bits_for_local_address(
        &self,
        cartridge_local_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        self.load_common_visible_rom_value_for_local_address(cartridge_local_address, access_width)
    }

    pub fn load_common_data_halfword_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        let address = normalize_bus_address(address);
        if is_game_pak_save_address(address) || (address & 1) != 0 {
            return self.load_halfword_value(address);
        }

        Ok(u32::from(self.load_halfword_aligned(address)?))
    }

    pub fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        let address = normalize_bus_address(address);
        if is_vram_address(address) && self.vram_reads_as_zero(address)? {
            return Ok(0);
        }
        if is_unmapped_low_memory_address(address) {
            return Ok(0);
        }

        self.read_mapped_u8_fast(address)
    }

    pub fn read_halfword(
        &self,
        address: u32,
    ) -> Result<u16, DolrusError> {
        let address = normalize_bus_address(address);
        let aligned_address = address & !1;
        let lower_byte = self.read_u8(aligned_address)?;
        let upper_byte = self.read_u8(offset_address(aligned_address, 1)?)?;

        Ok(u16::from_le_bytes([lower_byte, upper_byte]))
    }

    pub fn read_word(
        &self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        let address = normalize_bus_address(address);
        let aligned_address = address & !3;
        let lower_halfword = self.read_halfword(aligned_address)?;
        let upper_halfword = self.read_halfword(offset_address(aligned_address, 2)?)?;

        Ok(u32::from_le_bytes([
            lower_halfword as u8,
            (lower_halfword >> 8) as u8,
            upper_halfword as u8,
            (upper_halfword >> 8) as u8,
        ]))
    }

    pub fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let address = normalize_bus_address(address);
        self.write_u8_with_game_pak_interrupt_reporting(address, value)
            .map(|_| ())
    }

    pub fn store_common_mapped_value(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        let address = normalize_bus_address(address);
        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => {
                let stored_byte = value as u8;
                match address >> 24 {
                    0x02 => self.ewram_mut()?.write_u8(
                        mirrored_local_address_with_mask(address, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_LOCAL_MASK),
                        stored_byte,
                    ),
                    0x03 => self.iwram_mut()?.write_u8(
                        mirrored_local_address_with_mask(address, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_LOCAL_MASK),
                        stored_byte,
                    ),
                    0x05 => self.write_repeated_byte_to_aligned_halfword(address, stored_byte),
                    0x06 => {
                        if !self.vram_byte_store_is_writable(address)? {
                            return Ok(());
                        }

                        self.write_repeated_byte_to_aligned_halfword(address, stored_byte)
                    }
                    0x07 => Ok(()),
                    _ => self.unsupported_common_mapped_store(address, access_width),
                }?
            }
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let aligned_address = access_width.aligned_address(address);
                let stored_halfword = value as u16;
                match aligned_address >> 24 {
                    0x02 => self.ewram_mut()?.write_local_halfword_aligned(
                        mirrored_local_address_with_mask(aligned_address, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_LOCAL_MASK),
                        stored_halfword,
                    ),
                    0x03 => self.iwram_mut()?.write_local_halfword_aligned(
                        mirrored_local_address_with_mask(aligned_address, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_LOCAL_MASK),
                        stored_halfword,
                    ),
                    0x05 => self.palette_ram_mut()?.write_local_halfword_aligned(
                        mirrored_local_address_with_mask(aligned_address, GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_LOCAL_MASK),
                        stored_halfword,
                    ),
                    0x06 => {
                        if !self.vram_aligned_store_is_writable(aligned_address)? {
                            return Ok(());
                        }

                        self.video_ram_mut()?.write_local_halfword_aligned(
                            mirrored_local_address(aligned_address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1),
                            stored_halfword,
                        )
                    }
                    0x07 => self
                        .object_attribute_memory_mut()?
                        .write_local_halfword_aligned(
                            mirrored_local_address_with_mask(aligned_address, GBA_OAM_START_ADDRESS, GBA_OAM_LOCAL_MASK),
                            stored_halfword,
                        ),
                    _ => self.unsupported_common_mapped_store(address, access_width),
                }?
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let aligned_address = access_width.aligned_address(address);
                match aligned_address >> 24 {
                    0x02 => self.ewram_mut()?.write_local_word_aligned(
                        mirrored_local_address_with_mask(aligned_address, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_LOCAL_MASK),
                        value,
                    ),
                    0x03 => self.iwram_mut()?.write_local_word_aligned(
                        mirrored_local_address_with_mask(aligned_address, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_LOCAL_MASK),
                        value,
                    ),
                    0x05 => self.write_palette_local_word_mirrored(
                        mirrored_local_address_with_mask(aligned_address, GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_LOCAL_MASK),
                        value,
                    ),
                    0x06 => {
                        if !self.vram_aligned_store_is_writable(aligned_address)? {
                            return Ok(());
                        }

                        self.video_ram_mut()?.write_local_word_aligned(
                            mirrored_local_address(aligned_address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1),
                            value,
                        )
                    }
                    0x07 => self.object_attribute_memory_mut()?.write_local_word_aligned(
                        mirrored_local_address_with_mask(aligned_address, GBA_OAM_START_ADDRESS, GBA_OAM_LOCAL_MASK),
                        value,
                    ),
                    _ => self.unsupported_common_mapped_store(address, access_width),
                }?
            }
        }

        Ok(())
    }

    pub fn store_with_game_pak_interrupt_reporting(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        let address = normalize_bus_address(address);
        if is_game_pak_save_address(address) {
            return self.store_game_pak_save_value_with_game_pak_interrupt_reporting(address, access_width, value);
        }

        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => {
                let touches_joybus_transmit_registers = touches_joybus_transmit_register_window(address, 1);
                let game_pak_interrupt_request = self.write_u8_with_game_pak_interrupt_reporting(address, value as u8)?;
                if touches_joybus_transmit_registers {
                    self.mark_joybus_transfer_pending()?;
                }
                Ok(game_pak_interrupt_request)
            }
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let aligned_address = access_width.aligned_address(address);
                let touches_joybus_transmit_registers = touches_joybus_transmit_register_window(aligned_address, 2);
                let game_pak_interrupt_request = self.store_halfword_aligned_with_game_pak_interrupt_reporting(aligned_address, value as u16)?;
                if touches_joybus_transmit_registers {
                    self.mark_joybus_transfer_pending()?;
                }
                Ok(game_pak_interrupt_request)
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let aligned_address = access_width.aligned_address(address);
                let touches_joybus_transmit_registers = touches_joybus_transmit_register_window(aligned_address, 4);
                let game_pak_interrupt_request = self.store_word_aligned_with_game_pak_interrupt_reporting(aligned_address, value)?;
                if touches_joybus_transmit_registers {
                    self.mark_joybus_transfer_pending()?;
                }
                Ok(game_pak_interrupt_request)
            }
        }
    }

    fn write_u8_with_game_pak_interrupt_reporting(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        let address = normalize_bus_address(address);
        if is_bios_address(address) {
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_palette_ram_address(address) {
            self.write_repeated_byte_to_aligned_halfword(address, value)?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_vram_address(address) {
            if !self.vram_byte_store_is_writable(address)? {
                return Ok(GbaCartridgeGamePakInterruptRequest::none());
            }

            self.write_repeated_byte_to_aligned_halfword(address, value)?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_oam_address(address) {
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if let Some(cartridge_local_address) = translate_game_pak_cartridge_local_address(address) {
            return self
                .cartridge_mut()?
                .write_u8_and_report_game_pak_interrupt(cartridge_local_address, value);
        }
        if is_unmapped_low_memory_address(address) {
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }

        self.write_mapped_u8_fast(address, value)
    }

    fn write_aligned_u8_with_game_pak_interrupt_reporting(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        let address = normalize_bus_address(address);
        if is_bios_address(address) {
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if let Some(cartridge_local_address) = translate_game_pak_cartridge_local_address(address) {
            return self
                .cartridge_mut()?
                .write_u8_and_report_game_pak_interrupt(cartridge_local_address, value);
        }
        if is_unmapped_low_memory_address(address) {
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }

        self.write_mapped_u8_fast(address, value)
    }

    pub fn read_palette_entry(
        &self,
        palette_entry_index: usize,
    ) -> Result<u16, DolrusError> {
        if palette_entry_index >= GBA_PALETTE_RAM_ENTRY_COUNT {
            return Err(DolrusError::new(format!(
                "gba palette entry index {palette_entry_index} is out of range; valid entries are 0..{}",
                GBA_PALETTE_RAM_ENTRY_COUNT
            )));
        }

        let palette_entry_address = GBA_PALETTE_RAM_START_ADDRESS + (palette_entry_index as u32 * 2);
        self.read_mapped_halfword_aligned_fast(palette_entry_address)
    }

    pub fn copy_palette_entries(
        &self,
        start_palette_entry_index: usize,
        destination: &mut [u16],
    ) -> Result<(), DolrusError> {
        let end_palette_entry_index = start_palette_entry_index + destination.len();
        if end_palette_entry_index > GBA_PALETTE_RAM_ENTRY_COUNT {
            return Err(DolrusError::new(format!(
                "gba palette entry range {}..{} is out of range; valid entries are 0..{}",
                start_palette_entry_index, end_palette_entry_index, GBA_PALETTE_RAM_ENTRY_COUNT
            )));
        }

        let palette_entry_address = (start_palette_entry_index as u32) * 2;
        self.palette_ram()?
            .copy_local_halfwords_aligned(palette_entry_address, destination)
    }

    pub fn write_palette_entry(
        &mut self,
        palette_entry_index: usize,
        value: u16,
    ) -> Result<(), DolrusError> {
        if palette_entry_index >= GBA_PALETTE_RAM_ENTRY_COUNT {
            return Err(DolrusError::new(format!(
                "gba palette entry index {palette_entry_index} is out of range; valid entries are 0..{}",
                GBA_PALETTE_RAM_ENTRY_COUNT
            )));
        }

        let palette_entry_address = GBA_PALETTE_RAM_START_ADDRESS + (palette_entry_index as u32 * 2);
        let [lower_byte, upper_byte] = value.to_le_bytes();
        self.mapped_bus.write_u8(palette_entry_address, lower_byte)?;
        self.mapped_bus
            .write_u8(offset_address(palette_entry_address, 1)?, upper_byte)
    }

    pub fn read_video_ram_byte(
        &self,
        byte_offset: u32,
    ) -> Result<u8, DolrusError> {
        self.read_u8(video_ram_address(byte_offset)?)
    }

    pub fn read_video_ram_halfword(
        &self,
        byte_offset: u32,
    ) -> Result<u16, DolrusError> {
        let aligned_byte_offset = byte_offset & !1;
        let video_ram_address = video_ram_address(aligned_byte_offset)?;
        self.read_mapped_halfword_aligned_fast(video_ram_address)
    }

    pub fn copy_video_ram_halfwords(
        &self,
        byte_offset: u32,
        destination: &mut [u16],
    ) -> Result<(), DolrusError> {
        let aligned_byte_offset = byte_offset & !1;
        self.video_ram()?
            .copy_local_halfwords_aligned(aligned_byte_offset, destination)
    }

    pub fn copy_video_ram_bytes(
        &self,
        byte_offset: u32,
        destination: &mut [u8],
    ) -> Result<(), DolrusError> {
        self.video_ram()?.copy_local_bytes(byte_offset, destination)
    }

    pub fn write_video_ram_byte(
        &mut self,
        byte_offset: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.write_u8(video_ram_address(byte_offset)?, value)
    }

    pub fn write_video_ram_halfword(
        &mut self,
        byte_offset: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        let aligned_byte_offset = byte_offset & !1;
        self.store_halfword_aligned(video_ram_address(aligned_byte_offset)?, value)
    }

    pub fn read_object_attribute_halfword(
        &self,
        byte_offset: u32,
    ) -> Result<u16, DolrusError> {
        let aligned_byte_offset = byte_offset & !1;
        let object_attribute_address = object_attribute_address(aligned_byte_offset)?;
        self.read_mapped_halfword_aligned_fast(object_attribute_address)
    }

    pub fn write_object_attribute_halfword(
        &mut self,
        byte_offset: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        let aligned_byte_offset = byte_offset & !1;
        self.store_halfword_aligned(object_attribute_address(aligned_byte_offset)?, value)
    }

    pub fn with_io_register_bank<ResultValue>(
        &self,
        callback: impl FnOnce(&GbaIoRegisterBank) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        let io_register_bank = self.io_register_bank()?;

        callback(io_register_bank)
    }

    pub fn io_register_bank(&self) -> Result<&GbaIoRegisterBank, DolrusError> {
        self.mapped_bus
            .device(self.io_register_bank_handle)
            .and_then(GbaMemoryDevice::as_io_register_bank)
            .ok_or_else(|| DolrusError::new("gba io register bank handle is missing from the GBA memory map"))
    }

    pub fn with_io_register_bank_mut<ResultValue>(
        &mut self,
        callback: impl FnOnce(&mut GbaIoRegisterBank) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        let io_register_bank = self.io_register_bank_mut()?;

        callback(io_register_bank)
    }

    pub fn io_register_bank_mut(&mut self) -> Result<&mut GbaIoRegisterBank, DolrusError> {
        self.mapped_bus
            .device_mut(self.io_register_bank_handle)
            .and_then(GbaMemoryDevice::as_io_register_bank_mut)
            .ok_or_else(|| DolrusError::new("gba io register bank handle is missing from the GBA memory map"))
    }

    pub fn with_io_register_bank_and_non_io_memory_mut<ResultValue>(
        &mut self,
        callback: impl FnOnce(&mut GbaIoRegisterBank, &mut dyn GbaDetachedMemory) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        let cartridge_handle = self.cartridge_handle;

        self.mapped_bus
            .with_detached_device_view_mut(self.io_register_bank_handle, |io_register_bank_device, detached_bus| {
                let io_register_bank = io_register_bank_device
                    .as_io_register_bank_mut()
                    .ok_or_else(|| DolrusError::new("gba io register bank handle is missing from the GBA memory map"))?;
                let mut dma_memory_view = GbaDmaMemoryView::new(detached_bus, cartridge_handle, io_register_bank.display_control_register());

                callback(io_register_bank, &mut dma_memory_view)
            })
    }

    fn load_byte(
        &mut self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        let address = normalize_bus_address(address);
        Ok(self.load_aligned_bytes(address, 1)?[0])
    }

    fn load_game_pak_save_value(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        let address = normalize_bus_address(address);
        let loaded_byte = u32::from(self.load_byte(address)?);

        Ok(match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => loaded_byte,
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let duplicated_value = loaded_byte | (loaded_byte << 8);
                access_width.apply_load_rotation(address, duplicated_value)
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let duplicated_value = loaded_byte | (loaded_byte << 8) | (loaded_byte << 16) | (loaded_byte << 24);
                access_width.apply_load_rotation(address, duplicated_value)
            }
        })
    }

    fn load_halfword_aligned(
        &mut self,
        aligned_address: u32,
    ) -> Result<u16, DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        if let Some(eeprom_value) = self.load_game_pak_rom2_eeprom_halfword(aligned_address)? {
            return Ok(eeprom_value);
        }
        if is_io_address(aligned_address) {
            return self.load_io_halfword_aligned(aligned_address);
        }
        self.read_mapped_halfword_aligned_fast(aligned_address)
    }

    fn load_word_aligned(
        &mut self,
        aligned_address: u32,
    ) -> Result<u32, DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        if is_io_address(aligned_address) {
            return self.load_io_word_aligned(aligned_address);
        }
        self.read_mapped_word_aligned_fast(aligned_address)
    }

    fn load_io_halfword_aligned(
        &mut self,
        aligned_address: u32,
    ) -> Result<u16, DolrusError> {
        if touches_joybus_receive_register_window(aligned_address, 2) {
            let loaded_bytes = self.load_aligned_bytes(aligned_address, 2)?;
            return Ok(u16::from_le_bytes([loaded_bytes[0], loaded_bytes[1]]));
        }

        let Some(local_address) = io_local_address_in_addressable_window(aligned_address, 2)? else {
            return Ok(0);
        };
        let register_bank = self.io_register_bank()?;
        Ok(register_bank.read_local_halfword_fast(local_address as u16))
    }

    fn load_io_word_aligned(
        &mut self,
        aligned_address: u32,
    ) -> Result<u32, DolrusError> {
        if touches_joybus_receive_register_window(aligned_address, 4) {
            return Ok(u32::from_le_bytes(self.load_aligned_bytes(aligned_address, 4)?));
        }

        let Some(local_address) = io_local_address_in_addressable_window(aligned_address, 4)? else {
            return Ok(0);
        };
        let register_bank = self.io_register_bank()?;
        let lower_halfword = register_bank.read_local_halfword_fast(local_address as u16);
        let upper_halfword = register_bank.read_local_halfword_fast((local_address + 2) as u16);
        Ok(u32::from_le_bytes([
            lower_halfword as u8,
            (lower_halfword >> 8) as u8,
            upper_halfword as u8,
            (upper_halfword >> 8) as u8,
        ]))
    }

    fn store_halfword_aligned(
        &mut self,
        aligned_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        self.store_halfword_aligned_with_game_pak_interrupt_reporting(aligned_address, value)
            .map(|_| ())
    }

    fn store_halfword_aligned_with_game_pak_interrupt_reporting(
        &mut self,
        aligned_address: u32,
        value: u16,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        if self.store_game_pak_rom2_eeprom_halfword(aligned_address, value, 1)? {
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }

        if is_vram_address(aligned_address) && !self.vram_aligned_store_is_writable(aligned_address)? {
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_io_address(aligned_address) {
            self.store_io_halfword_aligned(aligned_address, value)?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if (GBA_EWRAM_START_ADDRESS..=GBA_EWRAM_END_ADDRESS).contains(&aligned_address) {
            self.ewram_mut()?.write_local_halfword_aligned(
                mirrored_local_address(aligned_address, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_BYTE_COUNT as u32),
                value,
            )?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if (GBA_IWRAM_START_ADDRESS..=GBA_IWRAM_END_ADDRESS).contains(&aligned_address) {
            self.iwram_mut()?.write_local_halfword_aligned(
                mirrored_local_address(aligned_address, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_BYTE_COUNT as u32),
                value,
            )?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_palette_ram_address(aligned_address) {
            self.palette_ram_mut()?.write_local_halfword_aligned(
                mirrored_local_address(aligned_address, GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_BYTE_COUNT as u32),
                value,
            )?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_vram_address(aligned_address) {
            self.video_ram_mut()?.write_local_halfword_aligned(
                mirrored_local_address(aligned_address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1),
                value,
            )?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_oam_address(aligned_address) {
            self.object_attribute_memory_mut()?
                .write_local_halfword_aligned(mirrored_local_address(aligned_address, GBA_OAM_START_ADDRESS, GBA_OAM_BYTE_COUNT as u32), value)?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }

        let [lower_byte, upper_byte] = value.to_le_bytes();
        let mut game_pak_interrupt_request = self.write_aligned_u8_with_game_pak_interrupt_reporting(aligned_address, lower_byte)?;
        game_pak_interrupt_request = game_pak_interrupt_request
            .merge_with_later(self.write_aligned_u8_with_game_pak_interrupt_reporting(offset_address(aligned_address, 1)?, upper_byte)?);

        Ok(game_pak_interrupt_request)
    }

    fn store_word_aligned_with_game_pak_interrupt_reporting(
        &mut self,
        aligned_address: u32,
        value: u32,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        if is_vram_address(aligned_address) && !self.vram_aligned_store_is_writable(aligned_address)? {
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_io_address(aligned_address) {
            let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
            self.store_io_halfword_aligned(aligned_address, u16::from_le_bytes([byte_0, byte_1]))?;
            self.store_io_halfword_aligned(offset_address(aligned_address, 2)?, u16::from_le_bytes([byte_2, byte_3]))?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if (GBA_EWRAM_START_ADDRESS..=GBA_EWRAM_END_ADDRESS).contains(&aligned_address) {
            self.ewram_mut()?.write_local_word_aligned(
                mirrored_local_address(aligned_address, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_BYTE_COUNT as u32),
                value,
            )?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if (GBA_IWRAM_START_ADDRESS..=GBA_IWRAM_END_ADDRESS).contains(&aligned_address) {
            self.iwram_mut()?.write_local_word_aligned(
                mirrored_local_address(aligned_address, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_BYTE_COUNT as u32),
                value,
            )?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_palette_ram_address(aligned_address) {
            self.write_palette_local_word_mirrored(
                mirrored_local_address(aligned_address, GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_BYTE_COUNT as u32),
                value,
            )?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_vram_address(aligned_address) {
            self.video_ram_mut()?.write_local_word_aligned(
                mirrored_local_address(aligned_address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1),
                value,
            )?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_oam_address(aligned_address) {
            self.object_attribute_memory_mut()?
                .write_local_word_aligned(mirrored_local_address(aligned_address, GBA_OAM_START_ADDRESS, GBA_OAM_BYTE_COUNT as u32), value)?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }

        let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
        let mut game_pak_interrupt_request = self.write_aligned_u8_with_game_pak_interrupt_reporting(aligned_address, byte_0)?;
        game_pak_interrupt_request =
            game_pak_interrupt_request.merge_with_later(self.write_aligned_u8_with_game_pak_interrupt_reporting(offset_address(aligned_address, 1)?, byte_1)?);
        game_pak_interrupt_request =
            game_pak_interrupt_request.merge_with_later(self.write_aligned_u8_with_game_pak_interrupt_reporting(offset_address(aligned_address, 2)?, byte_2)?);
        game_pak_interrupt_request =
            game_pak_interrupt_request.merge_with_later(self.write_aligned_u8_with_game_pak_interrupt_reporting(offset_address(aligned_address, 3)?, byte_3)?);

        Ok(game_pak_interrupt_request)
    }

    fn store_game_pak_save_value_with_game_pak_interrupt_reporting(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        let stored_byte = match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => value as u8,
            Arm7tdmiMemoryAccessWidth::Halfword => ((value >> (8 * (address & 0x1))) & 0xFF) as u8,
            Arm7tdmiMemoryAccessWidth::Word => ((value >> (8 * (address & 0x3))) & 0xFF) as u8,
        };

        self.write_u8_with_game_pak_interrupt_reporting(address, stored_byte)
    }

    fn firmware_mut(&mut self) -> Result<&mut GbaFirmware, DolrusError> {
        self.mapped_bus
            .device_mut(self.firmware_handle)
            .and_then(GbaMemoryDevice::as_firmware_mut)
            .ok_or_else(|| DolrusError::new("gba firmware handle is missing from the GBA memory map"))
    }

    fn firmware(&self) -> Result<&GbaFirmware, DolrusError> {
        self.mapped_bus
            .device(self.firmware_handle)
            .and_then(GbaMemoryDevice::as_firmware)
            .ok_or_else(|| DolrusError::new("gba firmware handle is missing from the GBA memory map"))
    }

    fn ewram(&self) -> Result<&GbaMemoryRegion, DolrusError> {
        self.mapped_bus
            .device(self.ewram_handle)
            .and_then(GbaMemoryDevice::as_memory_region)
            .ok_or_else(|| DolrusError::new("gba EWRAM handle is missing from the GBA memory map"))
    }

    fn ewram_mut(&mut self) -> Result<&mut GbaMemoryRegion, DolrusError> {
        self.mapped_bus
            .device_mut(self.ewram_handle)
            .and_then(GbaMemoryDevice::as_memory_region_mut)
            .ok_or_else(|| DolrusError::new("gba EWRAM handle is missing from the GBA memory map"))
    }

    fn iwram(&self) -> Result<&GbaMemoryRegion, DolrusError> {
        self.mapped_bus
            .device(self.iwram_handle)
            .and_then(GbaMemoryDevice::as_memory_region)
            .ok_or_else(|| DolrusError::new("gba IWRAM handle is missing from the GBA memory map"))
    }

    fn iwram_mut(&mut self) -> Result<&mut GbaMemoryRegion, DolrusError> {
        self.mapped_bus
            .device_mut(self.iwram_handle)
            .and_then(GbaMemoryDevice::as_memory_region_mut)
            .ok_or_else(|| DolrusError::new("gba IWRAM handle is missing from the GBA memory map"))
    }

    fn palette_ram(&self) -> Result<&GbaMemoryRegion, DolrusError> {
        self.mapped_bus
            .device(self.palette_ram_handle)
            .and_then(GbaMemoryDevice::as_memory_region)
            .ok_or_else(|| DolrusError::new("gba palette RAM handle is missing from the GBA memory map"))
    }

    fn palette_ram_mut(&mut self) -> Result<&mut GbaMemoryRegion, DolrusError> {
        self.mapped_bus
            .device_mut(self.palette_ram_handle)
            .and_then(GbaMemoryDevice::as_memory_region_mut)
            .ok_or_else(|| DolrusError::new("gba palette RAM handle is missing from the GBA memory map"))
    }

    fn read_palette_local_word_mirrored(
        &self,
        local_address: u32,
    ) -> Result<u32, DolrusError> {
        let lower_local_address = local_address & GBA_PALETTE_RAM_LOCAL_MASK & !1;
        let upper_local_address = lower_local_address.wrapping_add(Arm7tdmiMemoryAccessWidth::Halfword.byte_count()) & GBA_PALETTE_RAM_LOCAL_MASK;
        let palette_ram = self.palette_ram()?;
        let lower_halfword = palette_ram.read_local_halfword_aligned(lower_local_address)?;
        let upper_halfword = palette_ram.read_local_halfword_aligned(upper_local_address)?;
        Ok(u32::from_le_bytes([
            lower_halfword as u8,
            (lower_halfword >> 8) as u8,
            upper_halfword as u8,
            (upper_halfword >> 8) as u8,
        ]))
    }

    fn write_palette_local_word_mirrored(
        &mut self,
        local_address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        let lower_local_address = local_address & GBA_PALETTE_RAM_LOCAL_MASK & !1;
        let upper_local_address = lower_local_address.wrapping_add(Arm7tdmiMemoryAccessWidth::Halfword.byte_count()) & GBA_PALETTE_RAM_LOCAL_MASK;
        let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
        let palette_ram = self.palette_ram_mut()?;
        palette_ram.write_local_halfword_aligned(lower_local_address, u16::from_le_bytes([byte_0, byte_1]))?;
        palette_ram.write_local_halfword_aligned(upper_local_address, u16::from_le_bytes([byte_2, byte_3]))
    }

    fn video_ram(&self) -> Result<&GbaVideoRam, DolrusError> {
        self.mapped_bus
            .device(self.vram_handle)
            .and_then(GbaMemoryDevice::as_video_ram)
            .ok_or_else(|| DolrusError::new("gba video RAM handle is missing from the GBA memory map"))
    }

    fn video_ram_mut(&mut self) -> Result<&mut GbaVideoRam, DolrusError> {
        self.mapped_bus
            .device_mut(self.vram_handle)
            .and_then(GbaMemoryDevice::as_video_ram_mut)
            .ok_or_else(|| DolrusError::new("gba video RAM handle is missing from the GBA memory map"))
    }

    fn object_attribute_memory(&self) -> Result<&GbaMemoryRegion, DolrusError> {
        self.mapped_bus
            .device(self.oam_handle)
            .and_then(GbaMemoryDevice::as_memory_region)
            .ok_or_else(|| DolrusError::new("gba OAM handle is missing from the GBA memory map"))
    }

    fn object_attribute_memory_mut(&mut self) -> Result<&mut GbaMemoryRegion, DolrusError> {
        self.mapped_bus
            .device_mut(self.oam_handle)
            .and_then(GbaMemoryDevice::as_memory_region_mut)
            .ok_or_else(|| DolrusError::new("gba OAM handle is missing from the GBA memory map"))
    }

    fn cartridge_mut(&mut self) -> Result<&mut GbaCartridge, DolrusError> {
        self.mapped_bus
            .device_mut(self.cartridge_handle)
            .and_then(GbaMemoryDevice::as_cartridge_mut)
            .ok_or_else(|| DolrusError::new("gba cartridge handle is missing from the GBA memory map"))
    }

    fn cartridge(&self) -> Result<&GbaCartridge, DolrusError> {
        self.mapped_bus
            .device(self.cartridge_handle)
            .and_then(GbaMemoryDevice::as_cartridge)
            .ok_or_else(|| DolrusError::new("gba cartridge handle is missing from the GBA memory map"))
    }

    fn load_game_pak_rom2_eeprom_halfword(
        &mut self,
        aligned_address: u32,
    ) -> Result<Option<u16>, DolrusError> {
        if !is_game_pak_rom2_ex_address(aligned_address) {
            return Ok(None);
        }

        let cartridge = self.cartridge_mut()?;
        Ok(cartridge.read_eeprom_halfword())
    }

    fn store_game_pak_rom2_eeprom_halfword(
        &mut self,
        aligned_address: u32,
        value: u16,
        remaining_transfer_unit_count: u32,
    ) -> Result<bool, DolrusError> {
        if !is_game_pak_rom2_ex_address(aligned_address) {
            return Ok(false);
        }

        let cartridge = self.cartridge_mut()?;
        Ok(cartridge.write_eeprom_halfword(value, remaining_transfer_unit_count))
    }

    fn store_io_halfword_aligned(
        &mut self,
        aligned_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        let Some(local_address) = io_local_address_in_addressable_window(aligned_address, 2)? else {
            return Ok(());
        };

        self.with_io_register_bank_mut(|register_bank| register_bank.write_halfword(local_address, value))
    }

    fn vram_byte_store_is_writable(
        &self,
        address: u32,
    ) -> Result<bool, DolrusError> {
        gba_vram_access_policy::vram_byte_store_is_writable(address, self.current_display_control()?)
    }

    fn vram_aligned_store_is_writable(
        &self,
        address: u32,
    ) -> Result<bool, DolrusError> {
        gba_vram_access_policy::vram_aligned_store_is_writable(address, self.current_display_control()?)
    }

    fn vram_reads_as_zero(
        &self,
        address: u32,
    ) -> Result<bool, DolrusError> {
        gba_vram_access_policy::vram_reads_as_zero(address, self.current_display_control()?)
    }

    fn current_display_control(&self) -> Result<GbaDisplayControl, DolrusError> {
        self.with_io_register_bank(|register_bank| Ok(register_bank.display_control_register()))
    }

    fn write_repeated_byte_to_aligned_halfword(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let aligned_address = normalize_bus_address(address & !1);
        let repeated_halfword = u16::from_le_bytes([value, value]);
        match aligned_address >> 24 {
            0x05 => {
                return self.palette_ram_mut()?.write_local_halfword_aligned(
                    mirrored_local_address_with_mask(aligned_address, GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_LOCAL_MASK),
                    repeated_halfword,
                );
            }
            0x06 => {
                return self.video_ram_mut()?.write_local_halfword_aligned(
                    mirrored_local_address(aligned_address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1),
                    repeated_halfword,
                );
            }
            _ => {}
        }

        self.write_mapped_u8_fast(aligned_address, value)?;
        self.write_mapped_u8_fast(offset_address(aligned_address, 1)?, value)
            .map(|_| ())
    }

    fn unsupported_common_mapped_store(
        &self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        Err(DolrusError::new(format!(
            "gba common mapped store address 0x{address:08X} with width {:?} did not resolve to a supported common mapped store path",
            access_width
        )))
    }

    fn read_mapped_u8_fast(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        let address = normalize_bus_address(address);
        match address >> 24 {
            0x00 => {
                if is_bios_address(address) {
                    return self.firmware()?.read_u8(address);
                }
                self.mapped_bus.read_u8(address)
            }
            0x02 => self
                .ewram()?
                .read_u8(mirrored_local_address_with_mask(address, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_LOCAL_MASK)),
            0x03 => self
                .iwram()?
                .read_u8(mirrored_local_address_with_mask(address, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_LOCAL_MASK)),
            0x04 => {
                let Some(local_address) = io_local_address_in_addressable_window(address, 1)? else {
                    return Ok(0);
                };
                let register_bank = self.io_register_bank()?;
                Ok(register_bank.read_local_byte_fast(local_address as u16))
            }
            0x05 => self.palette_ram()?.read_u8(mirrored_local_address_with_mask(
                address,
                GBA_PALETTE_RAM_START_ADDRESS,
                GBA_PALETTE_RAM_LOCAL_MASK,
            )),
            0x06 => {
                if self.vram_reads_as_zero(address)? {
                    return Ok(0);
                }

                self.video_ram()?
                    .read_u8(mirrored_local_address(address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1))
            }
            0x07 => self
                .object_attribute_memory()?
                .read_u8(mirrored_local_address_with_mask(address, GBA_OAM_START_ADDRESS, GBA_OAM_LOCAL_MASK)),
            0x08..=0x0E => {
                if let Some(cartridge_local_address) = translate_game_pak_cartridge_local_address(address) {
                    return self.cartridge()?.read_u8(cartridge_local_address);
                }

                self.mapped_bus.read_u8(address)
            }
            _ => self.mapped_bus.read_u8(address),
        }
    }

    fn read_mapped_halfword_aligned_fast(
        &self,
        aligned_address: u32,
    ) -> Result<u16, DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        match aligned_address >> 24 {
            0x00 => {
                if is_bios_address(aligned_address) {
                    return Ok(u16::from_le_bytes([
                        self.firmware()?.read_u8(aligned_address)?,
                        self.firmware()?.read_u8(aligned_address + 1)?,
                    ]));
                }
                Ok(0)
            }
            0x01 => Ok(0),
            0x02 => self
                .ewram()?
                .read_local_halfword_aligned(mirrored_local_address_with_mask(aligned_address, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_LOCAL_MASK)),
            0x03 => self
                .iwram()?
                .read_local_halfword_aligned(mirrored_local_address_with_mask(aligned_address, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_LOCAL_MASK)),
            0x04 => {
                let Some(local_address) = io_local_address_in_addressable_window(aligned_address, 2)? else {
                    return Ok(0);
                };
                let register_bank = self.io_register_bank()?;
                Ok(register_bank.read_local_halfword_fast(local_address as u16))
            }
            0x05 => self
                .palette_ram()?
                .read_local_halfword_aligned(mirrored_local_address_with_mask(
                    aligned_address,
                    GBA_PALETTE_RAM_START_ADDRESS,
                    GBA_PALETTE_RAM_LOCAL_MASK,
                )),
            0x06 => {
                if self.vram_reads_as_zero(aligned_address)? {
                    return Ok(0);
                }
                self.video_ram()?
                    .read_local_halfword_aligned(mirrored_local_address(aligned_address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1))
            }
            0x07 => self
                .object_attribute_memory()?
                .read_local_halfword_aligned(mirrored_local_address_with_mask(aligned_address, GBA_OAM_START_ADDRESS, GBA_OAM_LOCAL_MASK)),
            0x08..=0x0E => {
                if let Some(cartridge_local_address) = translate_game_pak_cartridge_local_address(aligned_address) {
                    return self
                        .cartridge()?
                        .read_rom_halfword_aligned(cartridge_local_address);
                }

                let lower_byte = self.read_mapped_u8_fast(aligned_address)?;
                let upper_byte = self.read_mapped_u8_fast(aligned_address + 1)?;
                Ok(u16::from_le_bytes([lower_byte, upper_byte]))
            }
            _ => {
                let lower_byte = self.read_mapped_u8_fast(aligned_address)?;
                let upper_byte = self.read_mapped_u8_fast(aligned_address + 1)?;
                Ok(u16::from_le_bytes([lower_byte, upper_byte]))
            }
        }
    }

    fn read_mapped_word_aligned_fast(
        &self,
        aligned_address: u32,
    ) -> Result<u32, DolrusError> {
        let aligned_address = normalize_bus_address(aligned_address);
        match aligned_address >> 24 {
            0x00 => {
                if is_bios_address(aligned_address) {
                    return Ok(u32::from_le_bytes([
                        self.firmware()?.read_u8(aligned_address)?,
                        self.firmware()?.read_u8(aligned_address + 1)?,
                        self.firmware()?.read_u8(aligned_address + 2)?,
                        self.firmware()?.read_u8(aligned_address + 3)?,
                    ]));
                }
                Ok(0)
            }
            0x01 => Ok(0),
            0x02 => self
                .ewram()?
                .read_local_word_aligned(mirrored_local_address_with_mask(aligned_address, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_LOCAL_MASK)),
            0x03 => self
                .iwram()?
                .read_local_word_aligned(mirrored_local_address_with_mask(aligned_address, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_LOCAL_MASK)),
            0x05 => self.read_palette_local_word_mirrored(mirrored_local_address_with_mask(
                aligned_address,
                GBA_PALETTE_RAM_START_ADDRESS,
                GBA_PALETTE_RAM_LOCAL_MASK,
            )),
            0x06 => {
                if self.vram_reads_as_zero(aligned_address)? {
                    return Ok(0);
                }
                self.video_ram()?
                    .read_local_word_aligned(mirrored_local_address(aligned_address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1))
            }
            0x07 => self
                .object_attribute_memory()?
                .read_local_word_aligned(mirrored_local_address_with_mask(aligned_address, GBA_OAM_START_ADDRESS, GBA_OAM_LOCAL_MASK)),
            0x08..=0x0E => {
                if let Some(cartridge_local_address) = translate_game_pak_cartridge_local_address(aligned_address) {
                    return self.cartridge()?.read_rom_word_aligned(cartridge_local_address);
                }

                self.read_mapped_word_from_halfwords(aligned_address)
            }
            _ => self.read_mapped_word_from_halfwords(aligned_address),
        }
    }

    fn read_mapped_word_from_halfwords(
        &self,
        aligned_address: u32,
    ) -> Result<u32, DolrusError> {
        let lower_halfword = self.read_mapped_halfword_aligned_fast(aligned_address)?;
        let upper_halfword = self.read_mapped_halfword_aligned_fast(aligned_address + 2)?;
        Ok(u32::from_le_bytes([
            lower_halfword as u8,
            (lower_halfword >> 8) as u8,
            upper_halfword as u8,
            (upper_halfword >> 8) as u8,
        ]))
    }

    fn write_mapped_u8_fast(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
        let address = normalize_bus_address(address);
        if is_bios_address(address) || is_unmapped_low_memory_address(address) {
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if let Some(cartridge_local_address) = translate_game_pak_cartridge_local_address(address) {
            return self
                .cartridge_mut()?
                .write_u8_and_report_game_pak_interrupt(cartridge_local_address, value);
        }
        if is_io_address(address) {
            let Some(local_address) = io_local_address_in_addressable_window(address, 1)? else {
                return Ok(GbaCartridgeGamePakInterruptRequest::none());
            };
            self.with_io_register_bank_mut(|register_bank| register_bank.write_u8(local_address, value))?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_ewram_address(address) {
            self.ewram_mut()?
                .write_u8(mirrored_local_address_with_mask(address, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_LOCAL_MASK), value)?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_iwram_address(address) {
            self.iwram_mut()?
                .write_u8(mirrored_local_address_with_mask(address, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_LOCAL_MASK), value)?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_palette_ram_address(address) {
            self.palette_ram_mut()?.write_u8(
                mirrored_local_address_with_mask(address, GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_LOCAL_MASK),
                value,
            )?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_vram_address(address) {
            self.video_ram_mut()?
                .write_u8(mirrored_local_address(address, GBA_VRAM_START_ADDRESS, GBA_VRAM_LOCAL_WINDOW_MASK + 1), value)?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }
        if is_oam_address(address) {
            self.object_attribute_memory_mut()?
                .write_u8(mirrored_local_address_with_mask(address, GBA_OAM_START_ADDRESS, GBA_OAM_LOCAL_MASK), value)?;
            return Ok(GbaCartridgeGamePakInterruptRequest::none());
        }

        self.mapped_bus.write_u8(address, value)?;
        Ok(GbaCartridgeGamePakInterruptRequest::none())
    }
}

const fn mirrored_local_address(
    address: u32,
    start_address: u32,
    byte_count: u32,
) -> u32 {
    address.wrapping_sub(start_address) % byte_count
}

const fn mirrored_local_address_with_mask(
    address: u32,
    start_address: u32,
    local_mask: u32,
) -> u32 {
    address.wrapping_sub(start_address) & local_mask
}

fn transfer_byte_count(
    access_width: Arm7tdmiMemoryAccessWidth,
    transfer_count: u32,
) -> Option<u32> {
    let access_byte_width = match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => 1,
        Arm7tdmiMemoryAccessWidth::Halfword => 2,
        Arm7tdmiMemoryAccessWidth::Word => 4,
    };

    transfer_count.checked_mul(access_byte_width)
}

fn direct_safe_bulk_fill_local_address(
    aligned_address: u32,
    start_address: u32,
    local_mask: u32,
    region_byte_count: usize,
    transfer_byte_count: u32,
) -> Option<u32> {
    if transfer_byte_count == 0 {
        return None;
    }

    let local_address = mirrored_local_address_with_mask(aligned_address, start_address, local_mask);
    let end_local_address = local_address.checked_add(transfer_byte_count.checked_sub(1)?)?;
    if u64::from(end_local_address) >= region_byte_count as u64 {
        return None;
    }

    Some(local_address)
}

fn direct_safe_bulk_copy_local_address(
    aligned_address: u32,
    start_address: u32,
    local_mask: u32,
    region_byte_count: usize,
    transfer_byte_count: u32,
) -> Option<u32> {
    direct_safe_bulk_fill_local_address(aligned_address, start_address, local_mask, region_byte_count, transfer_byte_count)
}

fn direct_safe_bulk_copy_surface_has_partial_overlap(
    source: GbaMemoryMapDirectSafeBulkCopySourceSurface,
    destination: GbaMemoryMapDirectSafeBulkCopyDestinationSurface,
    transfer_byte_count: u32,
) -> bool {
    match (source, destination) {
        (
            GbaMemoryMapDirectSafeBulkCopySourceSurface::Ewram {
                local_address: source_local_address,
            },
            GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Ewram {
                local_address: destination_local_address,
            },
        )
        | (
            GbaMemoryMapDirectSafeBulkCopySourceSurface::Iwram {
                local_address: source_local_address,
            },
            GbaMemoryMapDirectSafeBulkCopyDestinationSurface::Iwram {
                local_address: destination_local_address,
            },
        ) => source_local_address != destination_local_address && local_ranges_overlap(source_local_address, destination_local_address, transfer_byte_count),
        _ => false,
    }
}

fn local_ranges_overlap(
    first_start: u32,
    second_start: u32,
    byte_count: u32,
) -> bool {
    let Some(first_end_exclusive) = first_start.checked_add(byte_count) else {
        return true;
    };
    let Some(second_end_exclusive) = second_start.checked_add(byte_count) else {
        return true;
    };
    first_start < second_end_exclusive && second_start < first_end_exclusive
}

fn direct_safe_dma_register_halfword_local_address(aligned_address: u32) -> Option<u16> {
    let dma_start_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DMA0SAD_LO_OFFSET);
    let dma_end_address = GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DMA3CNT_HI_OFFSET);
    if aligned_address < dma_start_address || aligned_address > dma_end_address {
        return None;
    }

    Some((aligned_address - GBA_IO_START_ADDRESS) as u16)
}

fn direct_safe_dma_register_word_local_address(aligned_address: u32) -> Option<u16> {
    let local_address = direct_safe_dma_register_halfword_local_address(aligned_address)?;
    let upper_halfword_address = aligned_address.checked_add(2)?;
    direct_safe_dma_register_halfword_local_address(upper_halfword_address)?;
    Some(local_address)
}

fn direct_safe_timer_control_register_halfword_local_address(aligned_address: u32) -> Option<u16> {
    let local_address = (aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_TM0CNT_HI_OFFSET))
        .then_some(GBA_IO_REGISTER_TM0CNT_HI_OFFSET)
        .or_else(|| (aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_TM1CNT_HI_OFFSET)).then_some(GBA_IO_REGISTER_TM1CNT_HI_OFFSET))
        .or_else(|| (aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_TM2CNT_HI_OFFSET)).then_some(GBA_IO_REGISTER_TM2CNT_HI_OFFSET))
        .or_else(|| (aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_TM3CNT_HI_OFFSET)).then_some(GBA_IO_REGISTER_TM3CNT_HI_OFFSET))?;
    Some(local_address)
}

fn direct_safe_sound_psg_mix_control_register_byte_local_address(aligned_address: u32) -> Option<u16> {
    let local_address = (aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET))
        .then_some(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET)
        .or_else(|| {
            (aligned_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET + 1)).then_some(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET + 1)
        })?;
    Some(local_address)
}

fn direct_safe_io_register_byte_local_address(address: u32) -> Option<u16> {
    let aligned_halfword_address = Arm7tdmiMemoryAccessWidth::Halfword.aligned_address(address);
    if direct_safe_dma_register_halfword_local_address(aligned_halfword_address).is_some()
        || aligned_halfword_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET)
        || aligned_halfword_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_VCOUNT_OFFSET)
        || aligned_halfword_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET)
        || aligned_halfword_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IE_OFFSET)
        || aligned_halfword_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IF_OFFSET)
        || aligned_halfword_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_IME_OFFSET)
        || aligned_halfword_address == GBA_IO_START_ADDRESS + u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET)
    {
        Some((address - GBA_IO_START_ADDRESS) as u16)
    } else {
        None
    }
}

fn io_local_address_in_addressable_window(
    address: u32,
    byte_count: u32,
) -> Result<Option<u32>, DolrusError> {
    let local_address = io_local_address(address)?;
    let Some(last_local_address) = local_address.checked_add(byte_count.saturating_sub(1)) else {
        return Ok(None);
    };

    if last_local_address >= GBA_IO_ADDRESSABLE_WINDOW_BYTE_COUNT as u32 {
        return Ok(None);
    }

    Ok(Some(local_address))
}

const fn is_ewram_address(address: u32) -> bool {
    (address >> 24) == (GBA_EWRAM_START_ADDRESS >> 24)
}

const fn is_iwram_address(address: u32) -> bool {
    (address >> 24) == (GBA_IWRAM_START_ADDRESS >> 24)
}

impl Arm7tdmiMemory for GbaMemoryMap {
    fn load_byte_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        if is_game_pak_save_address(address) {
            return self.load_game_pak_save_value(address, Arm7tdmiMemoryAccessWidth::Byte);
        }

        Ok(u32::from(self.load_byte(address)?))
    }

    fn load_halfword_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        if is_game_pak_save_address(address) {
            return self.load_game_pak_save_value(address, Arm7tdmiMemoryAccessWidth::Halfword);
        }

        let aligned_address = Arm7tdmiMemoryAccessWidth::Halfword.aligned_address(address);
        let loaded_value = u32::from(self.load_halfword_aligned(aligned_address)?);
        Ok(Arm7tdmiMemoryAccessWidth::Halfword.apply_load_rotation(address, loaded_value))
    }

    fn load_word_value(
        &mut self,
        address: u32,
    ) -> Result<u32, DolrusError> {
        if is_game_pak_save_address(address) {
            return self.load_game_pak_save_value(address, Arm7tdmiMemoryAccessWidth::Word);
        }

        let aligned_address = Arm7tdmiMemoryAccessWidth::Word.aligned_address(address);
        let loaded_value = self.load_word_aligned(aligned_address)?;
        Ok(Arm7tdmiMemoryAccessWidth::Word.apply_load_rotation(address, loaded_value))
    }

    fn store_byte_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store_with_game_pak_interrupt_reporting(address, Arm7tdmiMemoryAccessWidth::Byte, value)
            .map(|_| ())
    }

    fn store_halfword_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store_with_game_pak_interrupt_reporting(address, Arm7tdmiMemoryAccessWidth::Halfword, value)
            .map(|_| ())
    }

    fn store_word_value(
        &mut self,
        address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store_with_game_pak_interrupt_reporting(address, Arm7tdmiMemoryAccessWidth::Word, value)
            .map(|_| ())
    }

    fn load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => self.load_byte_value(address),
            Arm7tdmiMemoryAccessWidth::Halfword => self.load_halfword_value(address),
            Arm7tdmiMemoryAccessWidth::Word => self.load_word_value(address),
        }
    }

    fn store(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => self.store_byte_value(address, value),
            Arm7tdmiMemoryAccessWidth::Halfword => self.store_halfword_value(address, value),
            Arm7tdmiMemoryAccessWidth::Word => self.store_word_value(address, value),
        }
    }
}
