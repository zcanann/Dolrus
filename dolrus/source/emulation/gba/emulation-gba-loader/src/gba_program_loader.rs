use common_errors::DolrusError;
use emulation_gba_cartridge::GbaCartridge;
use emulation_gba_firmware::GbaFirmware;
use emulation_gba_machine::GbaMachine;

use crate::{GbaCartridgeLoadMetadata, GbaFirmwareLoadMetadata, GbaProgramLoadReport, GbaProgramLoadRequest};

#[derive(Debug, Default)]
pub struct GbaProgramLoader;

impl GbaProgramLoader {
    /// Builds a fresh GBA machine from BIOS, cartridge, and optional multiboot bytes, then initializes its boot entry.
    pub fn load_machine(load_request: GbaProgramLoadRequest<'_>) -> Result<(GbaMachine, GbaProgramLoadReport), DolrusError> {
        if load_request.cartridge_save_bytes().is_some() && load_request.cartridge_rom_bytes().is_none() {
            return Err(DolrusError::new(
                "gba program loader cartridge save bytes require cartridge ROM bytes in the same load request",
            ));
        }
        if !load_request.has_boot_media() {
            return Err(DolrusError::new(
                "gba program loader requires BIOS bytes, cartridge ROM bytes, or multiboot EWRAM payload bytes",
            ));
        }

        let firmware_metadata = load_request
            .bios_bytes()
            .map(inspect_firmware_bytes)
            .transpose()?;
        let cartridge_metadata = load_request
            .cartridge_rom_bytes()
            .map(inspect_cartridge_rom_bytes)
            .transpose()?;

        let mut machine = GbaMachine::new()?;
        if let Some(bios_bytes) = load_request.bios_bytes() {
            machine.load_bios_bytes(bios_bytes)?;
        }
        if let Some(cartridge_rom_bytes) = load_request.cartridge_rom_bytes() {
            machine.load_cartridge_rom_bytes(cartridge_rom_bytes)?;
        }
        if let Some(cartridge_save_bytes) = load_request.cartridge_save_bytes() {
            machine.load_cartridge_save_bytes(cartridge_save_bytes)?;
        }
        if let Some(multiboot_ewram_payload_bytes) = load_request.multiboot_ewram_payload_bytes() {
            machine.load_multiboot_payload_bytes(multiboot_ewram_payload_bytes)?;
        }

        let cartridge_metadata = cartridge_metadata
            .map(|cartridge_metadata| {
                machine
                    .cartridge_provisioned_save_type()
                    .map(|provisioned_save_type| cartridge_metadata.with_provisioned_save_type(provisioned_save_type))
            })
            .transpose()?;

        let boot_path = machine.initialize_loaded_program_entry()?;
        let load_report = GbaProgramLoadReport::new(boot_path, firmware_metadata, cartridge_metadata);
        Ok((machine, load_report))
    }
}

fn inspect_firmware_bytes(bios_bytes: &[u8]) -> Result<GbaFirmwareLoadMetadata, DolrusError> {
    let mut firmware = GbaFirmware::new();
    firmware.load_bios_bytes(bios_bytes)?;

    let bios_checksum = firmware
        .bios_checksum()
        .ok_or_else(|| DolrusError::new("gba firmware metadata inspection expected a loaded BIOS checksum"))?;
    let image_kind = firmware
        .bios_image_kind()
        .ok_or_else(|| DolrusError::new("gba firmware metadata inspection expected a loaded BIOS image kind"))?;

    Ok(GbaFirmwareLoadMetadata::new(bios_checksum, image_kind))
}

fn inspect_cartridge_rom_bytes(cartridge_rom_bytes: &[u8]) -> Result<GbaCartridgeLoadMetadata, DolrusError> {
    let mut cartridge = GbaCartridge::new();
    cartridge.load_rom_bytes(cartridge_rom_bytes)?;

    let header = cartridge
        .header()
        .cloned()
        .ok_or_else(|| DolrusError::new("gba cartridge metadata inspection expected a parsed cartridge header"))?;

    Ok(GbaCartridgeLoadMetadata::new(
        cartridge.detected_save_type(),
        header,
        cartridge.pristine_rom_byte_count(),
        cartridge.visible_rom_byte_count(),
    ))
}
