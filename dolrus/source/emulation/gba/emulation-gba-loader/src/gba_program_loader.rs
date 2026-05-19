use common_errors::DolrusError;
use emulation_gba_machine::{GbaMachine, GbaMachineBootPath};

use crate::gba_cartridge_override::lookup_cartridge_override;
use crate::{GbaCartridgeLoadMetadata, GbaFirmwareLoadMetadata, GbaProgramLoadReport, GbaProgramLoadRequest};

#[derive(Debug, Default)]
pub struct GbaProgramLoader;

impl GbaProgramLoader {
    /// Inspects cartridge media metadata without committing to a full machine boot path.
    pub fn inspect_cartridge_media(load_request: GbaProgramLoadRequest<'_>) -> Result<GbaCartridgeLoadMetadata, DolrusError> {
        validate_cartridge_side_media_request(&load_request)?;

        if !load_request.has_cartridge_rom_media() {
            return Err(DolrusError::new(
                "gba program loader cartridge inspection requires cartridge ROM media in the same load request",
            ));
        };

        let mut machine = GbaMachine::new()?;
        load_requested_cartridge_media(&mut machine, &load_request)?;

        build_loaded_cartridge_metadata(&machine)?
            .ok_or_else(|| DolrusError::new("gba program loader expected cartridge metadata after loading cartridge media for inspection"))
    }

    /// Builds a fresh GBA machine from BIOS, cartridge, and optional multiboot bytes, then initializes its boot entry.
    pub fn load_machine(load_request: GbaProgramLoadRequest<'_>) -> Result<(GbaMachine, GbaProgramLoadReport), DolrusError> {
        validate_cartridge_side_media_request(&load_request)?;
        if !load_request.has_boot_media() {
            return Err(DolrusError::new(
                "gba program loader requires BIOS bytes, cartridge ROM media, or multiboot EWRAM payload bytes",
            ));
        }

        let mut machine = GbaMachine::new()?;
        if let Some(bios_bytes) = load_request.bios_bytes() {
            machine.load_bios_bytes(bios_bytes)?;
        }
        if load_request.has_cartridge_rom_media() {
            load_requested_cartridge_media(&mut machine, &load_request)?;
        }
        if let Some(multiboot_ewram_payload_bytes) = load_request.multiboot_ewram_payload_bytes() {
            machine.load_multiboot_payload_bytes(multiboot_ewram_payload_bytes)?;
        }

        let boot_path = machine.initialize_loaded_program_entry()?;
        let load_report = Self::build_machine_load_report(&machine, boot_path)?;
        Ok((machine, load_report))
    }

    /// Captures owner-facing load metadata for the machine's current media state without mutating execution state.
    pub fn build_machine_load_report(
        machine: &GbaMachine,
        boot_path: GbaMachineBootPath,
    ) -> Result<GbaProgramLoadReport, DolrusError> {
        let firmware_metadata = build_loaded_firmware_metadata(machine)?;
        let cartridge_metadata = build_loaded_cartridge_metadata(machine)?;

        Ok(GbaProgramLoadReport::new(boot_path, firmware_metadata, cartridge_metadata))
    }
}

fn validate_cartridge_side_media_request(load_request: &GbaProgramLoadRequest<'_>) -> Result<(), DolrusError> {
    if load_request.cartridge_save_bytes().is_some() && !load_request.has_cartridge_rom_media() {
        return Err(DolrusError::new(
            "gba program loader cartridge save bytes require cartridge ROM media in the same load request",
        ));
    }
    if !load_request.queued_e_reader_scan_card_bytes().is_empty() && !load_request.has_cartridge_rom_media() {
        return Err(DolrusError::new(
            "gba program loader queued e-reader scan cards require cartridge ROM media in the same load request",
        ));
    }

    Ok(())
}

fn load_requested_cartridge_media(
    machine: &mut GbaMachine,
    load_request: &GbaProgramLoadRequest<'_>,
) -> Result<(), DolrusError> {
    match load_request.cartridge_rom_load_plan() {
        Some(cartridge_rom_load_plan) => match load_request.cartridge_rom_static_prepared_image_identity() {
            Some(static_prepared_image_identity) => {
                machine.load_cartridge_rom_plan_with_static_prepared_image_identity(cartridge_rom_load_plan, static_prepared_image_identity)?
            }
            None => machine.load_cartridge_rom_plan(cartridge_rom_load_plan)?,
        },
        None => {
            let Some(cartridge_rom_bytes) = load_request.cartridge_rom_bytes() else {
                return Err(DolrusError::new(
                    "gba program loader expected cartridge ROM media after validating the cartridge load request",
                ));
            };
            machine.load_cartridge_rom_bytes(cartridge_rom_bytes)?;
        }
    }
    apply_cartridge_override(machine)?;

    if let Some(cartridge_save_bytes) = load_request.cartridge_save_bytes() {
        machine.load_cartridge_save_bytes(cartridge_save_bytes)?;
    }
    for queued_scan_card_bytes in load_request.queued_e_reader_scan_card_bytes() {
        machine.queue_cartridge_e_reader_scan_card_bytes(queued_scan_card_bytes)?;
    }

    Ok(())
}

fn apply_cartridge_override(machine: &mut GbaMachine) -> Result<(), DolrusError> {
    let Some(cartridge_header) = machine.cartridge_header()? else {
        return Ok(());
    };
    let Some(cartridge_override) = lookup_cartridge_override(&cartridge_header) else {
        return Ok(());
    };

    if let Some(provisioned_save_type) = cartridge_override.provisioned_save_type() {
        machine.provision_cartridge_save_type(provisioned_save_type)?;
    }
    machine.provision_cartridge_rtc_backed_gpio(cartridge_override.requires_rtc_backed_gpio())?;
    machine.provision_cartridge_light_sensor(cartridge_override.requires_light_sensor())?;
    machine.provision_cartridge_gyro_sensor(cartridge_override.requires_gyro_sensor())?;
    machine.provision_cartridge_rumble(cartridge_override.requires_rumble())?;
    machine.provision_cartridge_e_reader(cartridge_override.requires_e_reader())?;
    machine.provision_cartridge_tilt_sensor(cartridge_override.requires_tilt_sensor())?;

    Ok(())
}

fn build_loaded_firmware_metadata(machine: &GbaMachine) -> Result<Option<GbaFirmwareLoadMetadata>, DolrusError> {
    match (machine.bios_checksum()?, machine.bios_image_kind()?) {
        (Some(bios_checksum), Some(image_kind)) => Ok(Some(GbaFirmwareLoadMetadata::new(bios_checksum, image_kind))),
        (None, None) => Ok(None),
        (Some(_), None) => Err(DolrusError::new(
            "gba program loader expected a loaded BIOS image kind when a BIOS checksum was present",
        )),
        (None, Some(_)) => Err(DolrusError::new(
            "gba program loader expected a loaded BIOS checksum when a BIOS image kind was present",
        )),
    }
}

fn build_loaded_cartridge_metadata(machine: &GbaMachine) -> Result<Option<GbaCartridgeLoadMetadata>, DolrusError> {
    let cartridge_header = machine.cartridge_header()?;
    let pristine_rom_byte_count = machine.cartridge_pristine_rom_byte_count()?;
    let visible_rom_byte_count = machine.cartridge_visible_rom_byte_count()?;
    let cartridge_hardware_state = machine.cartridge_hardware_state()?.unwrap_or_default();

    match (cartridge_header, pristine_rom_byte_count, visible_rom_byte_count) {
        (Some(header), Some(pristine_rom_byte_count), Some(visible_rom_byte_count)) => Ok(Some(
            GbaCartridgeLoadMetadata::new(
                machine.cartridge_detected_save_type()?,
                machine.cartridge_detected_rtc_gpio()?,
                header.clone(),
                pristine_rom_byte_count,
                visible_rom_byte_count,
            )
            .with_loaded_save_byte_count(machine.cartridge_loaded_save_byte_count()?)
            .with_queued_e_reader_scan_card_count(cartridge_hardware_state.e_reader_queued_scan_card_count())
            .with_provisioned_save_type(machine.cartridge_provisioned_save_type()?)
            .with_provisioned_rtc_backed_gpio(cartridge_hardware_state.provisioned_rtc_gpio())
            .with_provisioned_e_reader(cartridge_hardware_state.provisioned_e_reader())
            .with_provisioned_light_sensor(cartridge_hardware_state.provisioned_light_sensor())
            .with_provisioned_gyro_sensor(cartridge_hardware_state.provisioned_gyro_sensor())
            .with_provisioned_rumble(cartridge_hardware_state.provisioned_rumble())
            .with_provisioned_tilt_sensor(cartridge_hardware_state.provisioned_tilt_sensor())
            .with_required_hardware_features(
                lookup_cartridge_override(&header)
                    .map(|cartridge_override| cartridge_override.required_hardware_features())
                    .unwrap_or(&[]),
            ),
        )),
        (None, None, None) => Ok(None),
        (None, Some(_), _) | (None, _, Some(_)) => Err(DolrusError::new(
            "gba program loader expected a parsed cartridge header before reporting loaded ROM sizes",
        )),
        (Some(_), None, _) | (Some(_), _, None) => Err(DolrusError::new(
            "gba program loader expected loaded ROM sizes when a parsed cartridge header was present",
        )),
    }
}
