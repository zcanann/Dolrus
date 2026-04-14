use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use emulation_gba_loader::{GbaCartridgeHardwareFeature, GbaCartridgeLoadMetadata, GbaProgramLoadRequest, GbaProgramLoader};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HeadlessGbaCartridgeInspectionRequest {
    cartridge_rom_file_path: String,
    cartridge_save_file_path: Option<String>,
    e_reader_scan_card_file_paths: Vec<String>,
}

impl HeadlessGbaCartridgeInspectionRequest {
    pub(crate) fn new(cartridge_rom_file_path: String) -> Self {
        Self {
            cartridge_rom_file_path,
            cartridge_save_file_path: None,
            e_reader_scan_card_file_paths: Vec::new(),
        }
    }

    pub(crate) fn with_cartridge_save_file_path(
        mut self,
        cartridge_save_file_path: String,
    ) -> Self {
        self.cartridge_save_file_path = Some(cartridge_save_file_path);
        self
    }

    pub(crate) fn with_e_reader_scan_card_file_path(
        mut self,
        e_reader_scan_card_file_path: String,
    ) -> Self {
        self.e_reader_scan_card_file_paths
            .push(e_reader_scan_card_file_path);
        self
    }

    pub(crate) fn cartridge_rom_file_path(&self) -> &str {
        &self.cartridge_rom_file_path
    }

    pub(crate) fn cartridge_save_file_path(&self) -> Option<&str> {
        self.cartridge_save_file_path.as_deref()
    }

    pub(crate) fn e_reader_scan_card_file_paths(&self) -> &[String] {
        &self.e_reader_scan_card_file_paths
    }
}

pub(crate) fn inspect_gba_cartridge_and_format_output(inspection_request: &HeadlessGbaCartridgeInspectionRequest) -> Result<String, DolrusError> {
    let cartridge_rom_bytes = read_binary_file(inspection_request.cartridge_rom_file_path(), "GBA cartridge ROM file")?;
    let cartridge_save_bytes = inspection_request
        .cartridge_save_file_path()
        .map(|cartridge_save_file_path| read_binary_file(cartridge_save_file_path, "GBA cartridge save file"))
        .transpose()?;
    let queued_e_reader_scan_card_bytes = inspection_request
        .e_reader_scan_card_file_paths()
        .iter()
        .map(|e_reader_scan_card_file_path| read_binary_file(e_reader_scan_card_file_path, "e-reader scan card file"))
        .collect::<Result<Vec<_>, _>>()?;
    let queued_e_reader_scan_card_byte_slices = queued_e_reader_scan_card_bytes
        .iter()
        .map(Vec::as_slice)
        .collect::<Vec<_>>();

    let mut load_request = GbaProgramLoadRequest::new().with_cartridge_rom_bytes(&cartridge_rom_bytes);
    if let Some(cartridge_save_bytes) = cartridge_save_bytes.as_deref() {
        load_request = load_request.with_cartridge_save_bytes(cartridge_save_bytes);
    }
    if !queued_e_reader_scan_card_byte_slices.is_empty() {
        load_request = load_request.with_queued_e_reader_scan_card_bytes(&queued_e_reader_scan_card_byte_slices);
    }

    let cartridge_metadata = GbaProgramLoader::inspect_cartridge_media(load_request)?;

    Ok(format_gba_cartridge_inspection_output(inspection_request, &cartridge_metadata))
}

fn read_binary_file(
    file_path: &str,
    file_description: &str,
) -> Result<Vec<u8>, DolrusError> {
    fs::read(Path::new(file_path)).map_err(|error| DolrusError::new(format!("app-headless could not read {file_description} '{file_path}': {error}")))
}

fn format_gba_cartridge_inspection_output(
    inspection_request: &HeadlessGbaCartridgeInspectionRequest,
    cartridge_metadata: &GbaCartridgeLoadMetadata,
) -> String {
    let header = cartridge_metadata.header();
    let header_checksum = header.complement_check();
    let computed_header_checksum = header.computed_complement_check();
    let required_hardware_features = format_hardware_feature_list(cartridge_metadata.required_hardware_features());
    let unhandled_required_hardware_features = format_hardware_feature_list(cartridge_metadata.unhandled_required_hardware_features());
    let cartridge_save_path = inspection_request.cartridge_save_file_path().unwrap_or("none");
    let queued_scan_card_paths = if inspection_request.e_reader_scan_card_file_paths().is_empty() {
        String::from("none")
    } else {
        inspection_request.e_reader_scan_card_file_paths().join("|")
    };

    format!(
        "Dolrus headless GBA cartridge inspection completed.\ncartridge-rom path={}\ncartridge-save path={} loaded-bytes={}\ne-reader-scan-cards queued={} paths={}\nheader title={} code={} maker={} software-version={} checksum=0x{header_checksum:02X} computed-checksum=0x{computed_header_checksum:02X} checksum-valid={}\nrom-size pristine-bytes={} visible-bytes={}\nsave detected={} provisioned={}\nhardware detected-rtc={} provisioned-rtc={} e-reader={} light-sensor={} gyro-sensor={} rumble={} tilt-sensor={}\nrequired-hardware features={} unhandled={}",
        inspection_request.cartridge_rom_file_path(),
        cartridge_save_path,
        format_optional_usize(cartridge_metadata.loaded_save_byte_count()),
        cartridge_metadata.queued_e_reader_scan_card_count(),
        queued_scan_card_paths,
        header.game_title_text(),
        header.game_code_text(),
        header.maker_code_text(),
        header.software_version(),
        format_yes_no(header.has_valid_complement_check()),
        cartridge_metadata.pristine_rom_byte_count(),
        cartridge_metadata.visible_rom_byte_count(),
        format_optional_save_type(cartridge_metadata.detected_save_type()),
        format_optional_save_type(cartridge_metadata.provisioned_save_type()),
        format_yes_no(cartridge_metadata.detected_rtc_backed_gpio()),
        format_yes_no(cartridge_metadata.provisioned_rtc_backed_gpio()),
        format_yes_no(cartridge_metadata.provisioned_e_reader()),
        format_yes_no(cartridge_metadata.provisioned_light_sensor()),
        format_yes_no(cartridge_metadata.provisioned_gyro_sensor()),
        format_yes_no(cartridge_metadata.provisioned_rumble()),
        format_yes_no(cartridge_metadata.provisioned_tilt_sensor()),
        required_hardware_features,
        unhandled_required_hardware_features,
    )
}

fn format_optional_usize(value: Option<usize>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| String::from("none"))
}

fn format_optional_save_type<T: std::fmt::Debug>(value: Option<T>) -> String {
    value
        .map(|value| format!("{value:?}"))
        .unwrap_or_else(|| String::from("none"))
}

fn format_hardware_feature_list(hardware_features: &[GbaCartridgeHardwareFeature]) -> String {
    if hardware_features.is_empty() {
        return String::from("none");
    }

    hardware_features
        .iter()
        .map(|hardware_feature| match hardware_feature {
            GbaCartridgeHardwareFeature::EReader => "EReader",
            GbaCartridgeHardwareFeature::GyroSensor => "GyroSensor",
            GbaCartridgeHardwareFeature::LightSensor => "LightSensor",
            GbaCartridgeHardwareFeature::RtcBackedGpio => "RtcBackedGpio",
            GbaCartridgeHardwareFeature::Rumble => "Rumble",
            GbaCartridgeHardwareFeature::TiltSensor => "TiltSensor",
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn format_yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}
