use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_common_bus::{AddressRange, AddressTranslation, BusDevice, BusDeviceHandle, MappedBus};
use emulation_gba_cartridge::{
    GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT, GBA_CARTRIDGE_SAVE_WINDOW_BYTE_COUNT, GbaCartridge, GbaCartridgeEReaderScanStatus, GbaCartridgeEepromState,
    GbaCartridgeHeader, GbaCartridgeSaveType,
};
use emulation_gba_firmware::{GbaFirmware, GbaFirmwareImageKind};
use emulation_gba_io::{
    GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET,
    GBA_IO_REGISTER_JOYSTAT_OFFSET, GbaDisplayControl, GbaIoRegisterBank,
};

use crate::gba_detached_memory::GbaDetachedMemory;
use crate::gba_dma_memory_view::GbaDmaMemoryView;
use crate::gba_memory_device::GbaMemoryDevice;
use crate::gba_memory_region::{GbaMemoryRegion, GbaMemoryWritePolicy};
use crate::gba_video_ram::GbaVideoRam;
use crate::gba_vram_access_policy;

pub use emulation_gba_cartridge::GbaCartridgeGamePakInterruptRequest;

const GBA_BIOS_START_ADDRESS: u32 = 0x0000_0000;
const GBA_BIOS_END_ADDRESS: u32 = 0x0000_3FFF;

const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_EWRAM_END_ADDRESS: u32 = 0x02FF_FFFF;
const GBA_EWRAM_BYTE_COUNT: usize = 0x0004_0000;

const GBA_IWRAM_START_ADDRESS: u32 = 0x0300_0000;
const GBA_IWRAM_END_ADDRESS: u32 = 0x03FF_FFFF;
const GBA_IWRAM_BYTE_COUNT: usize = 0x0000_8000;

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_END_ADDRESS: u32 = 0x0400_FFFF;
const GBA_JOYBUS_RECEIVE_STATUS_MASK: u16 = 0x0002;
const GBA_JOYBUS_TRANSFER_PENDING_STATUS_MASK: u16 = 0x0008;

const GBA_PALETTE_RAM_START_ADDRESS: u32 = 0x0500_0000;
const GBA_PALETTE_RAM_END_ADDRESS: u32 = 0x05FF_FFFF;
const GBA_PALETTE_RAM_BYTE_COUNT: usize = 0x0000_0400;
const GBA_PALETTE_RAM_ENTRY_COUNT: usize = GBA_PALETTE_RAM_BYTE_COUNT / 2;

const GBA_VRAM_START_ADDRESS: u32 = 0x0600_0000;
const GBA_VRAM_END_ADDRESS: u32 = 0x06FF_FFFF;
const GBA_VRAM_BYTE_COUNT: u32 = 0x0001_8000;

const GBA_OAM_START_ADDRESS: u32 = 0x0700_0000;
const GBA_OAM_END_ADDRESS: u32 = 0x07FF_FFFF;
const GBA_OAM_BYTE_COUNT: usize = 0x0000_0400;

const GBA_GAME_PAK_ROM0_START_ADDRESS: u32 = 0x0800_0000;
const GBA_GAME_PAK_ROM0_END_ADDRESS: u32 = 0x09FF_FFFF;
const GBA_GAME_PAK_ROM1_START_ADDRESS: u32 = 0x0A00_0000;
const GBA_GAME_PAK_ROM1_END_ADDRESS: u32 = 0x0BFF_FFFF;
const GBA_GAME_PAK_ROM2_START_ADDRESS: u32 = 0x0C00_0000;
const GBA_GAME_PAK_ROM2_END_ADDRESS: u32 = 0x0CFF_FFFF;
const GBA_GAME_PAK_ROM2_EX_START_ADDRESS: u32 = 0x0D00_0000;
const GBA_GAME_PAK_ROM2_EX_END_ADDRESS: u32 = 0x0DFF_FFFF;
const GBA_GAME_PAK_SAVE_START_ADDRESS: u32 = 0x0E00_0000;
const GBA_GAME_PAK_SAVE_END_ADDRESS: u32 = 0x0E00_FFFF;

#[derive(Debug)]
pub struct GbaMemoryMap {
    mapped_bus: MappedBus<GbaMemoryDevice>,
    firmware_handle: BusDeviceHandle,
    io_register_bank_handle: BusDeviceHandle,
    cartridge_handle: BusDeviceHandle,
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
            io_register_bank_handle,
            cartridge_handle,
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
        let cartridge = self.cartridge_mut()?;

        cartridge.load_rom_bytes(rom_bytes)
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
    ) -> Result<(), DolrusError> {
        self.cartridge_mut()?.advance_cycles(elapsed_cycles);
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

    pub fn cartridge_rom_loaded(&self) -> Result<bool, DolrusError> {
        Ok(self.cartridge()?.rom_loaded())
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
        let cartridge = self.cartridge()?;
        if !cartridge.rom_loaded() {
            return Ok(None);
        }

        Ok(Some(cartridge.pristine_rom_byte_count()))
    }

    pub fn cartridge_visible_rom_byte_count(&self) -> Result<Option<usize>, DolrusError> {
        let cartridge = self.cartridge()?;
        if !cartridge.rom_loaded() {
            return Ok(None);
        }

        Ok(Some(cartridge.visible_rom_byte_count()))
    }

    pub fn cartridge_loaded_save_byte_count(&self) -> Result<Option<usize>, DolrusError> {
        let cartridge = self.cartridge()?;
        if !cartridge.rom_loaded() {
            return Ok(None);
        }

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

    pub fn cartridge_tilt_sensor_sample_levels(&self) -> Result<Option<(u16, u16)>, DolrusError> {
        Ok(self.cartridge()?.tilt_sensor_sample_levels())
    }

    pub fn load_cpu_visible_bios_value(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        cpu_executing_in_bios: bool,
    ) -> Result<u32, DolrusError> {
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

    pub fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        if is_vram_address(address) && self.vram_reads_as_zero(address)? {
            return Ok(0);
        }
        if is_unmapped_low_memory_address(address) {
            return Ok(0);
        }

        self.mapped_bus.read_u8(address)
    }

    pub fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.write_u8_with_game_pak_interrupt_reporting(address, value)
            .map(|_| ())
    }

    pub fn store_with_game_pak_interrupt_reporting(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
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

        self.mapped_bus.write_u8(address, value)?;
        Ok(GbaCartridgeGamePakInterruptRequest::none())
    }

    fn write_aligned_u8_with_game_pak_interrupt_reporting(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<GbaCartridgeGamePakInterruptRequest, DolrusError> {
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

        self.mapped_bus.write_u8(address, value)?;
        Ok(GbaCartridgeGamePakInterruptRequest::none())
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
        let lower_byte = self.read_u8(palette_entry_address)?;
        let upper_byte = self.read_u8(offset_address(palette_entry_address, 1)?)?;

        Ok(u16::from_le_bytes([lower_byte, upper_byte]))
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
        let lower_byte = self.read_u8(video_ram_address)?;
        let upper_byte = self.read_u8(offset_address(video_ram_address, 1)?)?;

        Ok(u16::from_le_bytes([lower_byte, upper_byte]))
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
        let lower_byte = self.read_u8(object_attribute_address)?;
        let upper_byte = self.read_u8(offset_address(object_attribute_address, 1)?)?;

        Ok(u16::from_le_bytes([lower_byte, upper_byte]))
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
        let io_register_bank = self
            .mapped_bus
            .device(self.io_register_bank_handle)
            .and_then(GbaMemoryDevice::as_io_register_bank)
            .ok_or_else(|| DolrusError::new("gba io register bank handle is missing from the GBA memory map"))?;

        callback(io_register_bank)
    }

    pub fn with_io_register_bank_mut<ResultValue>(
        &mut self,
        callback: impl FnOnce(&mut GbaIoRegisterBank) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        let io_register_bank = self
            .mapped_bus
            .device_mut(self.io_register_bank_handle)
            .and_then(GbaMemoryDevice::as_io_register_bank_mut)
            .ok_or_else(|| DolrusError::new("gba io register bank handle is missing from the GBA memory map"))?;

        callback(io_register_bank)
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
        Ok(self.load_aligned_bytes(address, 1)?[0])
    }

    fn load_game_pak_save_value(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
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
        if let Some(eeprom_value) = self.load_game_pak_rom2_eeprom_halfword(aligned_address)? {
            return Ok(eeprom_value);
        }

        let loaded_bytes = self.load_aligned_bytes(aligned_address, 2)?;

        Ok(u16::from_le_bytes([loaded_bytes[0], loaded_bytes[1]]))
    }

    fn load_word_aligned(
        &mut self,
        aligned_address: u32,
    ) -> Result<u32, DolrusError> {
        Ok(u32::from_le_bytes(self.load_aligned_bytes(aligned_address, 4)?))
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
        let local_address = io_local_address(aligned_address)?;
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
        let aligned_address = address & !1;
        self.mapped_bus.write_u8(aligned_address, value)?;
        self.mapped_bus
            .write_u8(offset_address(aligned_address, 1)?, value)
    }

    fn load_aligned_bytes(
        &mut self,
        aligned_address: u32,
        byte_count: u32,
    ) -> Result<[u8; 4], DolrusError> {
        if touches_joybus_receive_register_window(aligned_address, byte_count) {
            return self.load_io_bytes_and_clear_joybus_receive_status(aligned_address, byte_count);
        }

        let mut loaded_bytes = [0; 4];
        for byte_index in 0..byte_count {
            loaded_bytes[byte_index as usize] = self.read_u8(offset_address(aligned_address, byte_index)?)?;
        }

        Ok(loaded_bytes)
    }

    fn load_io_bytes_and_clear_joybus_receive_status(
        &mut self,
        aligned_address: u32,
        byte_count: u32,
    ) -> Result<[u8; 4], DolrusError> {
        let local_address = aligned_address
            .checked_sub(GBA_IO_START_ADDRESS)
            .ok_or_else(|| {
                DolrusError::new(format!(
                    "GBA IO access at 0x{aligned_address:08X} is below the IO window start 0x{GBA_IO_START_ADDRESS:08X}"
                ))
            })?;

        self.with_io_register_bank_mut(|register_bank| {
            let mut loaded_bytes = [0; 4];
            for byte_index in 0..byte_count {
                loaded_bytes[byte_index as usize] = register_bank.read_u8(local_address + byte_index)?;
            }

            clear_joybus_receive_status(register_bank)?;
            Ok(loaded_bytes)
        })
    }
}

impl Arm7tdmiMemory for GbaMemoryMap {
    fn load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        if is_game_pak_save_address(address) {
            return self.load_game_pak_save_value(address, access_width);
        }

        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(self.load_byte(address)?)),
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let aligned_address = access_width.aligned_address(address);
                let loaded_value = u32::from(self.load_halfword_aligned(aligned_address)?);
                Ok(access_width.apply_load_rotation(address, loaded_value))
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let aligned_address = access_width.aligned_address(address);
                let loaded_value = self.load_word_aligned(aligned_address)?;
                Ok(access_width.apply_load_rotation(address, loaded_value))
            }
        }
    }

    fn store(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.store_with_game_pak_interrupt_reporting(address, access_width, value)
            .map(|_| ())
    }
}

fn touches_joybus_receive_register_window(
    aligned_address: u32,
    byte_count: u32,
) -> bool {
    let Some(local_address) = aligned_address.checked_sub(GBA_IO_START_ADDRESS) else {
        return false;
    };
    if aligned_address > GBA_IO_END_ADDRESS {
        return false;
    }

    let Some(access_end_address) = local_address.checked_add(byte_count.saturating_sub(1)) else {
        return false;
    };
    let joybus_receive_start_address = u32::from(GBA_IO_REGISTER_JOY_RECV_LO_OFFSET);
    let joybus_receive_end_address = u32::from(GBA_IO_REGISTER_JOY_RECV_HI_OFFSET) + 1;

    local_address <= joybus_receive_end_address && access_end_address >= joybus_receive_start_address
}

const fn is_unmapped_low_memory_address(address: u32) -> bool {
    address > GBA_BIOS_END_ADDRESS && address < GBA_EWRAM_START_ADDRESS
}

const fn is_bios_address(address: u32) -> bool {
    address <= GBA_BIOS_END_ADDRESS
}

fn is_palette_ram_address(address: u32) -> bool {
    (GBA_PALETTE_RAM_START_ADDRESS..=GBA_PALETTE_RAM_END_ADDRESS).contains(&address)
}

fn is_vram_address(address: u32) -> bool {
    (GBA_VRAM_START_ADDRESS..=GBA_VRAM_END_ADDRESS).contains(&address)
}

fn is_oam_address(address: u32) -> bool {
    (GBA_OAM_START_ADDRESS..=GBA_OAM_END_ADDRESS).contains(&address)
}

fn is_game_pak_save_address(address: u32) -> bool {
    (GBA_GAME_PAK_SAVE_START_ADDRESS..=GBA_GAME_PAK_SAVE_END_ADDRESS).contains(&address)
}

fn is_io_address(address: u32) -> bool {
    (GBA_IO_START_ADDRESS..=GBA_IO_END_ADDRESS).contains(&address)
}

fn is_game_pak_rom2_ex_address(address: u32) -> bool {
    (GBA_GAME_PAK_ROM2_EX_START_ADDRESS..=GBA_GAME_PAK_ROM2_EX_END_ADDRESS).contains(&address)
}

fn translate_game_pak_cartridge_local_address(address: u32) -> Option<u32> {
    if (GBA_GAME_PAK_ROM0_START_ADDRESS..=GBA_GAME_PAK_ROM0_END_ADDRESS).contains(&address) {
        return Some(address - GBA_GAME_PAK_ROM0_START_ADDRESS);
    }
    if (GBA_GAME_PAK_ROM1_START_ADDRESS..=GBA_GAME_PAK_ROM1_END_ADDRESS).contains(&address) {
        return Some(address - GBA_GAME_PAK_ROM1_START_ADDRESS);
    }
    if (GBA_GAME_PAK_ROM2_START_ADDRESS..=GBA_GAME_PAK_ROM2_END_ADDRESS).contains(&address) {
        return Some(address - GBA_GAME_PAK_ROM2_START_ADDRESS);
    }
    if (GBA_GAME_PAK_ROM2_EX_START_ADDRESS..=GBA_GAME_PAK_ROM2_EX_END_ADDRESS).contains(&address) {
        return Some(address - GBA_GAME_PAK_ROM2_EX_START_ADDRESS);
    }
    if (GBA_GAME_PAK_SAVE_START_ADDRESS..=GBA_GAME_PAK_SAVE_END_ADDRESS).contains(&address) {
        return Some(GBA_CARTRIDGE_ROM_WINDOW_BYTE_COUNT as u32 + (address - GBA_GAME_PAK_SAVE_START_ADDRESS));
    }

    None
}

fn touches_joybus_transmit_register_window(
    aligned_address: u32,
    byte_count: u32,
) -> bool {
    let Some(local_address) = aligned_address.checked_sub(GBA_IO_START_ADDRESS) else {
        return false;
    };
    if aligned_address > GBA_IO_END_ADDRESS {
        return false;
    }

    let Some(access_end_address) = local_address.checked_add(byte_count.saturating_sub(1)) else {
        return false;
    };
    let joybus_transmit_start_address = u32::from(GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET);
    let joybus_transmit_end_address = u32::from(GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET) + 1;

    local_address <= joybus_transmit_end_address && access_end_address >= joybus_transmit_start_address
}

fn clear_joybus_receive_status(register_bank: &mut GbaIoRegisterBank) -> Result<(), DolrusError> {
    let joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?;
    register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), joybus_status & !GBA_JOYBUS_RECEIVE_STATUS_MASK)
}

fn io_local_address(aligned_address: u32) -> Result<u32, DolrusError> {
    aligned_address
        .checked_sub(GBA_IO_START_ADDRESS)
        .ok_or_else(|| {
            DolrusError::new(format!(
                "GBA IO access at 0x{aligned_address:08X} is below the IO window start 0x{GBA_IO_START_ADDRESS:08X}"
            ))
        })
}

impl GbaMemoryMap {
    fn mark_joybus_transfer_pending(&mut self) -> Result<(), DolrusError> {
        self.with_io_register_bank_mut(mark_joybus_transfer_pending)
    }
}

fn mark_joybus_transfer_pending(register_bank: &mut GbaIoRegisterBank) -> Result<(), DolrusError> {
    let joybus_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?;
    register_bank.write_halfword(
        u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET),
        joybus_status | GBA_JOYBUS_TRANSFER_PENDING_STATUS_MASK,
    )
}

fn offset_address(
    base_address: u32,
    offset: u32,
) -> Result<u32, DolrusError> {
    base_address
        .checked_add(offset)
        .ok_or_else(|| DolrusError::new(format!("GBA memory address 0x{base_address:08X} overflowed by 0x{offset:08X}")))
}

fn video_ram_address(byte_offset: u32) -> Result<u32, DolrusError> {
    if byte_offset >= GBA_VRAM_BYTE_COUNT {
        return Err(DolrusError::new(format!(
            "gba video RAM byte offset 0x{byte_offset:08X} is out of range; valid offsets are 0x00000000..0x{:08X}",
            GBA_VRAM_BYTE_COUNT - 1
        )));
    }

    offset_address(GBA_VRAM_START_ADDRESS, byte_offset)
}

fn object_attribute_address(byte_offset: u32) -> Result<u32, DolrusError> {
    if byte_offset as usize >= GBA_OAM_BYTE_COUNT {
        return Err(DolrusError::new(format!(
            "gba object attribute byte offset 0x{byte_offset:08X} is out of range; valid offsets are 0x00000000..0x{:08X}",
            GBA_OAM_BYTE_COUNT - 1
        )));
    }

    offset_address(GBA_OAM_START_ADDRESS, byte_offset)
}

#[cfg(test)]
mod tests {
    use emulation_gba_io::{
        GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET,
        GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET,
    };

    use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
    use emulation_gba_cartridge::{GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT, GbaCartridgeHeader, GbaCartridgeSaveType};
    use emulation_gba_firmware::{GBA_FIRMWARE_BIOS_BYTE_COUNT, GBA_OFFICIAL_BIOS_CHECKSUM};

    use crate::gba_detached_memory::GbaDetachedMemory;

    use super::{GBA_OAM_BYTE_COUNT, GbaMemoryMap};

    #[test]
    fn routes_the_bios_window_through_the_gba_firmware_device() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
        bios_bytes[0x0000..0x0004].copy_from_slice(&GBA_OFFICIAL_BIOS_CHECKSUM.to_le_bytes());

        memory_map.load_bios_bytes(&bios_bytes).unwrap();

        assert_eq!(memory_map.read_u8(0x0000_0002).unwrap(), 0xAE);
        memory_map.write_u8(0x0000_0000, 0xAA).unwrap();
        memory_map
            .store(0x0000_0000, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)
            .unwrap();

        assert_eq!(memory_map.read_u8(0x0000_0000).unwrap(), 0x7F);
        assert_eq!(memory_map.read_u8(0x0000_0001).unwrap(), 0x18);
    }

    #[test]
    fn ignores_bios_stores_when_no_bios_is_loaded() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map.write_u8(0x0000_0001, 0xAA).unwrap();
        memory_map
            .store(0x0000_0000, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
            .unwrap();

        assert_eq!(memory_map.read_u8(0x0000_0000).unwrap(), 0x00);
        assert_eq!(memory_map.read_u8(0x0000_0001).unwrap(), 0x00);
    }

    #[test]
    fn reports_loaded_bios_and_cartridge_presence() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];
        bios_bytes[0x0000..0x0004].copy_from_slice(&GBA_OFFICIAL_BIOS_CHECKSUM.to_le_bytes());

        assert!(!memory_map.bios_loaded().unwrap());
        assert!(!memory_map.cartridge_rom_loaded().unwrap());

        memory_map.load_bios_bytes(&bios_bytes).unwrap();
        memory_map
            .load_cartridge_rom_bytes(&build_test_cartridge_rom(0x0002_0000))
            .unwrap();

        assert!(memory_map.bios_loaded().unwrap());
        assert!(memory_map.cartridge_rom_loaded().unwrap());
    }

    #[test]
    fn mirrors_ewram_across_the_full_bus_window() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map.write_u8(0x0204_0001, 0x5A).unwrap();

        assert_eq!(memory_map.read_u8(0x0200_0001).unwrap(), 0x5A);
    }

    #[test]
    fn mirrors_iwram_across_the_full_bus_window() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map.write_u8(0x0300_8003, 0xC3).unwrap();

        assert_eq!(memory_map.read_u8(0x0300_0003).unwrap(), 0xC3);
    }

    #[test]
    fn applies_arm7tdmi_unaligned_word_load_rotation_rules() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        memory_map.write_u8(0x0200_0000, 0x44).unwrap();
        memory_map.write_u8(0x0200_0001, 0x33).unwrap();
        memory_map.write_u8(0x0200_0002, 0x22).unwrap();
        memory_map.write_u8(0x0200_0003, 0x11).unwrap();

        let loaded_value = memory_map
            .load(0x0200_0001, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        assert_eq!(loaded_value, 0x4411_2233);
    }

    #[test]
    fn stores_halfwords_at_aligned_addresses_and_truncates_to_sixteen_bits() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .store(0x0300_0003, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234_5678)
            .unwrap();

        assert_eq!(memory_map.read_u8(0x0300_0002).unwrap(), 0x78);
        assert_eq!(memory_map.read_u8(0x0300_0003).unwrap(), 0x56);
        assert_eq!(memory_map.read_u8(0x0300_0004).unwrap(), 0x00);
    }

    #[test]
    fn routes_palette_ram_through_the_mirrored_window_and_repeats_byte_stores_across_halfwords() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map.write_u8(0x0500_0001, 0x5A).unwrap();
        memory_map
            .store(0x0500_0402, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
            .unwrap();

        assert_eq!(
            memory_map
                .load(0x0500_0000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x5A5A
        );
        assert_eq!(
            memory_map
                .load(0x0500_0002, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x1234
        );
        assert_eq!(memory_map.read_palette_entry(0).unwrap(), 0x5A5A);
        assert_eq!(memory_map.read_palette_entry(1).unwrap(), 0x1234);
    }

    #[test]
    fn rejects_out_of_range_palette_entry_reads() {
        let memory_map = GbaMemoryMap::new().unwrap();

        let read_error = memory_map.read_palette_entry(512).unwrap_err();

        assert_eq!(read_error.message(), "gba palette entry index 512 is out of range; valid entries are 0..512");
    }

    #[test]
    fn routes_vram_through_the_mirrored_window_and_applies_mode_sensitive_byte_store_rules() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .store(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
            .unwrap();
        memory_map.write_u8(0x0600_0001, 0x5A).unwrap();
        memory_map.write_u8(0x0601_0001, 0xA5).unwrap();
        memory_map
            .store(
                0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0083,
            )
            .unwrap();
        memory_map.write_u8(0x0601_2001, 0x77).unwrap();
        memory_map.write_u8(0x0601_4001, 0x66).unwrap();

        assert_eq!(
            memory_map
                .load(0x0601_0000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x1234
        );
        assert_eq!(
            memory_map
                .load(0x0600_0000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x5A5A
        );
        assert_eq!(
            memory_map
                .load(0x0601_2000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x7777
        );
        assert_eq!(
            memory_map
                .load(0x0601_4000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0000
        );
    }

    #[test]
    fn bitmap_modes_treat_the_first_half_of_the_upper_vram_mirror_as_inaccessible() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .store(
                0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0083,
            )
            .unwrap();
        memory_map
            .store(0x0601_0000, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
            .unwrap();
        memory_map
            .store(0x0601_4000, Arm7tdmiMemoryAccessWidth::Word, 0x5566_7788)
            .unwrap();
        memory_map
            .store(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)
            .unwrap();
        memory_map
            .store(0x0601_8004, Arm7tdmiMemoryAccessWidth::Word, 0xCAFE_BABE)
            .unwrap();
        memory_map
            .store(0x0601_C004, Arm7tdmiMemoryAccessWidth::Halfword, 0xA55A)
            .unwrap();

        assert_eq!(
            memory_map
                .load(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0000
        );
        assert_eq!(memory_map.read_u8(0x0601_8001).unwrap(), 0x00);
        assert_eq!(
            memory_map
                .load(0x0601_8004, Arm7tdmiMemoryAccessWidth::Word)
                .unwrap(),
            0x0000_0000
        );
        assert_eq!(
            memory_map
                .load(0x0601_0000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x1234
        );
        assert_eq!(
            memory_map
                .load(0x0601_C000, Arm7tdmiMemoryAccessWidth::Word)
                .unwrap(),
            0x5566_7788
        );
        assert_eq!(
            memory_map
                .load(0x0601_4004, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0xA55A
        );
    }

    #[test]
    fn routes_oam_through_the_mirrored_window_and_ignores_byte_stores() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map.write_u8(0x0700_0000, 0x7F).unwrap();
        memory_map
            .store(0x0700_0402, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
            .unwrap();

        assert_eq!(
            memory_map
                .load(0x0700_0000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0000
        );
        assert_eq!(
            memory_map
                .load(0x0700_0002, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x1234
        );
    }

    #[test]
    fn exposes_explicit_object_attribute_halfword_helpers() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .write_object_attribute_halfword(0x0002, 0x1234)
            .unwrap();

        assert_eq!(memory_map.read_object_attribute_halfword(0x0002).unwrap(), 0x1234);
        assert_eq!(
            memory_map
                .load(0x0700_0002, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x1234
        );
    }

    #[test]
    fn rejects_out_of_range_object_attribute_halfword_reads() {
        let memory_map = GbaMemoryMap::new().unwrap();

        let read_error = memory_map
            .read_object_attribute_halfword(GBA_OAM_BYTE_COUNT as u32)
            .unwrap_err();

        assert_eq!(
            read_error.message(),
            "gba object attribute byte offset 0x00000400 is out of range; valid offsets are 0x00000000..0x000003FF"
        );
    }

    #[test]
    fn joybus_receive_register_loads_clear_the_receive_status_bit() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .with_io_register_bank_mut(|register_bank| {
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOY_RECV_LO_OFFSET), 0x3344)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOY_RECV_HI_OFFSET), 0x1122)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), 0x0002)?;
                Ok(())
            })
            .unwrap();

        let loaded_value = memory_map
            .load(0x0400_0000 + u32::from(GBA_IO_REGISTER_JOY_RECV_LO_OFFSET), Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        assert_eq!(loaded_value, 0x1122_3344);
        memory_map
            .with_io_register_bank(|register_bank| {
                assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?, 0x0000);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn joybus_transmit_register_stores_raise_the_transfer_pending_status_bit() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .with_io_register_bank_mut(|register_bank| {
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET), 0x0030)?;
                Ok(())
            })
            .unwrap();

        memory_map
            .store(
                0x0400_0000 + u32::from(GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x1122,
            )
            .unwrap();

        memory_map
            .with_io_register_bank(|register_bank| {
                assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET))?, 0x1122);
                assert_eq!(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_JOYSTAT_OFFSET))?, 0x0038);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn routes_game_pak_rom_reads_through_the_loaded_cartridge() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let mut rom_bytes = build_test_cartridge_rom(0x0002_0000);
        rom_bytes[0x0000_0000] = 0x44;
        rom_bytes[0x0000_0001] = 0x33;
        rom_bytes[0x0000_1234] = 0xAB;

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        assert_eq!(memory_map.read_u8(0x0800_0000).unwrap(), 0x44);
        assert_eq!(memory_map.read_u8(0x0800_0001).unwrap(), 0x33);
        assert_eq!(memory_map.read_u8(0x0A00_1234).unwrap(), 0xAB);
        assert_eq!(memory_map.read_u8(0x0C00_1234).unwrap(), 0xAB);
    }

    #[test]
    fn rejects_runtime_writes_to_the_game_pak_rom_window() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom(0x0002_0000);
        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        let write_error = memory_map.write_u8(0x0800_0000, 0x99).unwrap_err();

        assert_eq!(write_error.message(), "gba cartridge ROM is read-only at local address 0x00000000");
    }

    #[test]
    fn exposes_open_bus_pattern_when_reading_past_the_visible_cartridge_size() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom(0x0002_0000);
        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        assert_eq!(memory_map.read_u8(0x0804_3210).unwrap(), expected_open_bus_byte(0x0004_3210));
        assert_eq!(memory_map.read_u8(0x0A04_3211).unwrap(), expected_open_bus_byte(0x0004_3211));
    }

    #[test]
    fn routes_the_game_pak_save_window_through_sram_backed_cartridges() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"SRAM_V");

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        memory_map.write_u8(0x0E00_1234, 0x5A).unwrap();

        assert_eq!(memory_map.read_u8(0x0E00_1234).unwrap(), 0x5A);
        assert_eq!(memory_map.read_u8(0x0E00_9234).unwrap(), 0x5A);
    }

    #[test]
    fn game_pak_save_accesses_follow_byte_wide_load_and_store_rules() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"SRAM_V");

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        memory_map.write_u8(0x0E00_0100, 0xA5).unwrap();

        assert_eq!(
            memory_map
                .load(0x0E00_0100, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0xA5A5
        );
        assert_eq!(
            memory_map
                .load(0x0E00_0100, Arm7tdmiMemoryAccessWidth::Word)
                .unwrap(),
            0xA5A5_A5A5
        );

        memory_map
            .store(0x0E00_0101, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234)
            .unwrap();
        memory_map
            .store(0x0E00_0102, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
            .unwrap();

        assert_eq!(memory_map.read_u8(0x0E00_0101).unwrap(), 0x12);
        assert_eq!(memory_map.read_u8(0x0E00_0102).unwrap(), 0x22);
    }

    #[test]
    fn routes_rom2_ex_halfword_accesses_through_the_eeprom_protocol_instead_of_rom_write_protection() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"EEPROM_V");

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        memory_map
            .store(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
            .unwrap();

        assert_eq!(
            memory_map
                .load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0001
        );
    }

    #[test]
    fn routes_game_pak_rom0_gpio_register_accesses_through_rtc_backed_cartridges() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom_with_rtc_signature(0x0002_0000);

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        memory_map
            .store(0x0800_00C8, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
            .unwrap();
        memory_map
            .store(0x0800_00C6, Arm7tdmiMemoryAccessWidth::Halfword, 0x0005)
            .unwrap();
        memory_map
            .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0005)
            .unwrap();

        assert_eq!(
            memory_map
                .load(0x0800_00C8, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0001
        );
        assert_eq!(
            memory_map
                .load(0x0800_00C6, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0005
        );
        assert_eq!(
            memory_map
                .load(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0007
        );
    }

    #[test]
    fn routes_game_pak_rom2_ex_and_save_window_accesses_through_e_reader_cartridges() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom(0x0002_0000);

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        memory_map
            .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
            .unwrap();
        memory_map.provision_cartridge_e_reader(true).unwrap();

        assert!(memory_map.cartridge_provisioned_e_reader().unwrap());
        assert_eq!(
            memory_map
                .load(0x0DF8_0000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0000
        );

        memory_map
            .store(0x0E00_FFB0, Arm7tdmiMemoryAccessWidth::Byte, 0x52)
            .unwrap();
        assert_eq!(
            memory_map
                .load(0x0E00_FFB0, Arm7tdmiMemoryAccessWidth::Byte)
                .unwrap(),
            0x52
        );
    }

    #[test]
    fn routes_e_reader_scan_card_queueing_through_the_memory_map() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom(0x0002_0000);
        let mut scan_card_bytes = vec![0; GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 3];

        scan_card_bytes[0..2].copy_from_slice(&0x1200u16.to_le_bytes());
        scan_card_bytes[2..4].copy_from_slice(&0x1201u16.to_le_bytes());
        scan_card_bytes[GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT..GBA_CARTRIDGE_EREADER_SCANLINE_BLOCK_BYTE_COUNT + 3]
            .copy_from_slice(&[0x34, 0x12, 0x56]);

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        memory_map
            .provision_cartridge_save_type(Some(GbaCartridgeSaveType::Flash1M))
            .unwrap();
        memory_map.provision_cartridge_e_reader(true).unwrap();
        memory_map
            .queue_cartridge_e_reader_scan_card_bytes(&scan_card_bytes)
            .unwrap();

        memory_map
            .store(0x0E00_FFB0, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
            .unwrap();
        memory_map
            .store(0x0E00_FFB0, Arm7tdmiMemoryAccessWidth::Byte, 0x18)
            .unwrap();

        assert_eq!(
            memory_map
                .load(0x0DFC_0000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x1200
        );
        assert_eq!(
            memory_map
                .load(0x0DFC_0002, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x1201
        );

        memory_map
            .store(0x0E00_FFB1, Arm7tdmiMemoryAccessWidth::Byte, 0x00)
            .unwrap();

        assert_eq!(
            memory_map
                .load(0x0DFC_0000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x1234
        );
        assert_eq!(
            memory_map
                .load(0x0DFC_0002, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0056
        );
    }

    #[test]
    fn routes_game_pak_rom0_gpio_writes_into_rumble_state() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom(0x0002_0000);

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        memory_map.provision_cartridge_rumble(true).unwrap();

        assert!(memory_map.cartridge_provisioned_rumble().unwrap());
        assert!(!memory_map.cartridge_rumble_active().unwrap());

        memory_map
            .store(0x0800_00C8, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
            .unwrap();
        memory_map
            .store(0x0800_00C6, Arm7tdmiMemoryAccessWidth::Halfword, 0x0008)
            .unwrap();
        memory_map
            .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0008)
            .unwrap();

        assert!(memory_map.cartridge_rumble_active().unwrap());

        memory_map
            .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000)
            .unwrap();

        assert!(!memory_map.cartridge_rumble_active().unwrap());
    }

    #[test]
    fn routes_game_pak_rom0_gpio_reads_through_gyro_sensor_cartridges() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom(0x0002_0000);

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        memory_map.provision_cartridge_gyro_sensor(true).unwrap();
        memory_map.set_cartridge_gyro_sensor_sample(0x0ABC).unwrap();

        assert!(memory_map.cartridge_provisioned_gyro_sensor().unwrap());

        memory_map
            .store(0x0800_00C8, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
            .unwrap();
        memory_map
            .store(0x0800_00C6, Arm7tdmiMemoryAccessWidth::Halfword, 0x0003)
            .unwrap();

        memory_map
            .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0001)
            .unwrap();
        let mut streamed_sample = (memory_map
            .load(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap()
            >> 2)
            << 15;

        for bit_index in (0..15).rev() {
            memory_map
                .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0002)
                .unwrap();
            memory_map
                .store(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword, 0x0000)
                .unwrap();
            streamed_sample |= (memory_map
                .load(0x0800_00C4, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap()
                >> 2)
                << bit_index;
        }

        assert_eq!(streamed_sample, 0x0ABC);
    }

    #[test]
    fn routes_game_pak_rom0_byte_accesses_through_tilt_sensor_cartridges() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom(0x0002_0000);

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();
        memory_map.provision_cartridge_tilt_sensor(true).unwrap();
        memory_map
            .set_cartridge_tilt_sensor_sample_levels(0x0345, 0x0678)
            .unwrap();

        memory_map.write_u8(0x0800_8000, 0x55).unwrap();
        memory_map.write_u8(0x0800_8100, 0xAA).unwrap();

        assert_eq!(memory_map.read_u8(0x0800_8200).unwrap(), 0x45);
        assert_eq!(memory_map.read_u8(0x0800_8300).unwrap(), 0x83);
        assert_eq!(memory_map.read_u8(0x0800_8400).unwrap(), 0x78);
        assert_eq!(memory_map.read_u8(0x0800_8500).unwrap(), 0x06);
    }

    #[test]
    fn detached_dma_memory_view_routes_rom2_ex_eeprom_streams_into_cartridge_storage() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom(0x0002_0000);
        let expected_block_bytes = [0xCA, 0xFE, 0xBA, 0xBE, 0x12, 0x34, 0x56, 0x78];

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        memory_map
            .with_io_register_bank_and_non_io_memory_mut(|_register_bank, memory| {
                write_dma_eeprom_block(memory, 0x0040, 10, expected_block_bytes)?;
                begin_dma_eeprom_read(memory, 0x0040, 10)?;

                let loaded_block_bytes = read_dma_eeprom_block(memory)?;

                assert_eq!(loaded_block_bytes, expected_block_bytes);
                assert_eq!(memory.load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)?, 0x0000);
                Ok(())
            })
            .unwrap();

        memory_map.advance_cartridge_cycles(115_000).unwrap();
        assert_eq!(
            memory_map
                .load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0001
        );
    }

    #[test]
    fn detaches_the_io_register_bank_while_exposing_the_remaining_memory_map_for_dma() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .store(0x0200_0000, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
            .unwrap();

        memory_map
            .with_io_register_bank_and_non_io_memory_mut(|register_bank, memory| {
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), 0x1234)?;
                memory.store(0x0300_0000, Arm7tdmiMemoryAccessWidth::Word, 0x5566_7788)?;

                Ok(())
            })
            .unwrap();

        assert_eq!(
            memory_map
                .load(0x0300_0000, Arm7tdmiMemoryAccessWidth::Word)
                .unwrap(),
            0x5566_7788
        );
        assert_eq!(
            memory_map
                .load(0x0400_0000 + u32::from(GBA_IO_REGISTER_IE_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x1234
        );
    }

    #[test]
    fn detached_dma_memory_view_ignores_bios_and_unmapped_low_memory_stores() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let mut bios_bytes = [0u8; GBA_FIRMWARE_BIOS_BYTE_COUNT];

        bios_bytes[0x0000..0x0004].copy_from_slice(&GBA_OFFICIAL_BIOS_CHECKSUM.to_le_bytes());
        memory_map.load_bios_bytes(&bios_bytes).unwrap();

        memory_map
            .with_io_register_bank_and_non_io_memory_mut(|_register_bank, memory| {
                memory.store(0x0000_0000, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)?;
                memory.store(0x0000_4000, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)?;
                Ok(())
            })
            .unwrap();

        assert_eq!(memory_map.read_u8(0x0000_0000).unwrap(), 0x7F);
        assert_eq!(memory_map.read_u8(0x0000_0001).unwrap(), 0x18);
        assert_eq!(
            memory_map
                .load(0x0000_4000, Arm7tdmiMemoryAccessWidth::Word)
                .unwrap(),
            0x0000_0000
        );
    }

    #[test]
    fn detached_dma_memory_view_matches_bitmap_mode_vram_upper_mirror_rules() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        memory_map
            .store(
                0x0400_0000 + u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET),
                Arm7tdmiMemoryAccessWidth::Halfword,
                0x0083,
            )
            .unwrap();
        memory_map
            .store(0x0601_4000, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
            .unwrap();

        memory_map
            .with_io_register_bank_and_non_io_memory_mut(|_register_bank, memory| {
                assert_eq!(memory.load(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword)?, 0x0000);
                assert_eq!(memory.load(0x0601_C000, Arm7tdmiMemoryAccessWidth::Word)?, 0x1122_3344);

                memory.store(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)?;
                memory.store(0x0601_C004, Arm7tdmiMemoryAccessWidth::Halfword, 0xA55A)?;

                Ok(())
            })
            .unwrap();

        assert_eq!(
            memory_map
                .load(0x0601_8000, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0x0000
        );
        assert_eq!(
            memory_map
                .load(0x0601_4000, Arm7tdmiMemoryAccessWidth::Word)
                .unwrap(),
            0x1122_3344
        );
        assert_eq!(
            memory_map
                .load(0x0601_4004, Arm7tdmiMemoryAccessWidth::Halfword)
                .unwrap(),
            0xA55A
        );
    }

    #[test]
    fn detached_dma_memory_view_preserves_game_pak_save_byte_wide_access_rules() {
        let mut memory_map = GbaMemoryMap::new().unwrap();
        let rom_bytes = build_test_cartridge_rom_with_save_signature(0x0002_0000, b"SRAM_V");

        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        memory_map
            .with_io_register_bank_and_non_io_memory_mut(|_register_bank, memory| {
                memory.store(0x0E00_0203, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)?;
                assert_eq!(memory.load(0x0E00_0203, Arm7tdmiMemoryAccessWidth::Word)?, 0x1111_1111);

                Ok(())
            })
            .unwrap();

        assert_eq!(memory_map.read_u8(0x0E00_0203).unwrap(), 0x11);
    }

    #[test]
    fn rejects_detached_io_accesses_from_the_dma_memory_view() {
        let mut memory_map = GbaMemoryMap::new().unwrap();

        let detached_io_access_error = memory_map
            .with_io_register_bank_and_non_io_memory_mut(|_register_bank, memory| {
                memory.load(0x0400_0000 + u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET), Arm7tdmiMemoryAccessWidth::Halfword)
            })
            .unwrap_err();

        assert_eq!(
            detached_io_access_error.message(),
            "gba dma memory view cannot access detached IO address 0x04000130; device-aware MMIO dispatch is required"
        );
    }

    fn build_test_cartridge_rom(rom_byte_count: usize) -> Vec<u8> {
        let mut rom_bytes = vec![0xFF; rom_byte_count];

        rom_bytes[0x0000..0x0004].copy_from_slice(&0xEA00_0000u32.to_le_bytes());
        rom_bytes[0x00A0..0x00AC].copy_from_slice(b"TEST GAME\0\0\0");
        rom_bytes[0x00AC..0x00B0].copy_from_slice(b"ABCE");
        rom_bytes[0x00B0..0x00B2].copy_from_slice(b"01");
        rom_bytes[0x00B2] = 0x96;
        rom_bytes[0x00B3] = 0x00;
        rom_bytes[0x00B4] = 0x00;
        rom_bytes[0x00B5..0x00BC].copy_from_slice(&[0x00; 7]);
        rom_bytes[0x00BC] = 3;
        rom_bytes[0x00BD] = GbaCartridgeHeader::compute_checksum_from_rom_bytes(&rom_bytes).unwrap();

        rom_bytes
    }

    fn build_test_cartridge_rom_with_save_signature(
        rom_byte_count: usize,
        save_signature: &[u8],
    ) -> Vec<u8> {
        let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
        rom_bytes[0x0100..0x0100 + save_signature.len()].copy_from_slice(save_signature);

        rom_bytes
    }

    fn build_test_cartridge_rom_with_rtc_signature(rom_byte_count: usize) -> Vec<u8> {
        let mut rom_bytes = build_test_cartridge_rom(rom_byte_count);
        rom_bytes[0x0100..0x0108].copy_from_slice(b"SIIRTC_V");

        rom_bytes
    }

    fn expected_open_bus_byte(local_address: u32) -> u8 {
        (((local_address >> 1) >> ((local_address & 0x1) * 8)) & 0xFF) as u8
    }

    fn write_dma_eeprom_block(
        memory: &mut dyn GbaDetachedMemory,
        block_index: u16,
        address_bit_count: u32,
        block_bytes: [u8; 8],
    ) -> Result<(), common_errors::DolrusError> {
        let mut remaining_transfer_unit_count = 2 + address_bit_count + 64 + 1;

        write_dma_eeprom_bit(memory, 1, remaining_transfer_unit_count)?;
        remaining_transfer_unit_count -= 1;
        write_dma_eeprom_bit(memory, 0, remaining_transfer_unit_count)?;
        remaining_transfer_unit_count -= 1;

        for address_bit_index in (0..address_bit_count).rev() {
            let address_bit = (u32::from(block_index) >> address_bit_index) & 0x1;
            write_dma_eeprom_bit(memory, address_bit as u16, remaining_transfer_unit_count)?;
            remaining_transfer_unit_count -= 1;
        }

        for block_byte in block_bytes {
            for bit_index in (0..8).rev() {
                let data_bit = (block_byte >> bit_index) & 0x1;
                write_dma_eeprom_bit(memory, u16::from(data_bit), remaining_transfer_unit_count)?;
                remaining_transfer_unit_count -= 1;
            }
        }

        write_dma_eeprom_bit(memory, 0, remaining_transfer_unit_count)?;
        Ok(())
    }

    fn begin_dma_eeprom_read(
        memory: &mut dyn GbaDetachedMemory,
        block_index: u16,
        address_bit_count: u32,
    ) -> Result<(), common_errors::DolrusError> {
        let mut remaining_transfer_unit_count = 2 + address_bit_count + 1;

        write_dma_eeprom_bit(memory, 1, remaining_transfer_unit_count)?;
        remaining_transfer_unit_count -= 1;
        write_dma_eeprom_bit(memory, 1, remaining_transfer_unit_count)?;
        remaining_transfer_unit_count -= 1;

        for address_bit_index in (0..address_bit_count).rev() {
            let address_bit = (u32::from(block_index) >> address_bit_index) & 0x1;
            write_dma_eeprom_bit(memory, address_bit as u16, remaining_transfer_unit_count)?;
            remaining_transfer_unit_count -= 1;
        }

        write_dma_eeprom_bit(memory, 0, remaining_transfer_unit_count)
    }

    fn read_dma_eeprom_block(memory: &mut dyn GbaDetachedMemory) -> Result<[u8; 8], common_errors::DolrusError> {
        for _padding_bit_index in 0..4 {
            assert_eq!(memory.load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)?, 0x0000);
        }

        let mut block_bytes = [0; 8];
        for block_byte in &mut block_bytes {
            let mut assembled_byte = 0u8;
            for _bit_index in 0..8 {
                assembled_byte <<= 1;
                assembled_byte |= (memory.load(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword)? & 0x1) as u8;
            }

            *block_byte = assembled_byte;
        }

        Ok(block_bytes)
    }

    fn write_dma_eeprom_bit(
        memory: &mut dyn GbaDetachedMemory,
        bit: u16,
        remaining_transfer_unit_count: u32,
    ) -> Result<(), common_errors::DolrusError> {
        memory.store_dma(0x0D00_0000, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(bit), remaining_transfer_unit_count)
    }
}
