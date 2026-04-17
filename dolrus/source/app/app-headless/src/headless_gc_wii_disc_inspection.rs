mod inspection_artifact;
mod output_formatting;

use std::fs;
use std::path::Path;

use self::inspection_artifact::{
    HeadlessGameCubeDiscInspectionArtifact, HeadlessGameCubeIplInspectionArtifact, HeadlessGcWiiDiscApploaderInspectionArtifact,
    HeadlessGcWiiDiscBootInspectionArtifact, HeadlessGcWiiDiscFstInspectionArtifact, HeadlessGcWiiDiscHeaderInspectionArtifact,
    HeadlessGcWiiDiscInspectionArtifact, HeadlessGcWiiDiscMainDolInspectionArtifact, HeadlessWiiDataPartitionInspectionArtifact,
    HeadlessWiiDiscInspectionArtifact, maybe_write_inspection_json_artifact,
};
use self::output_formatting::{format_common_key_indexes, format_disc_format, format_hex_u32, format_hex_u64, format_yes_no};
use common_errors::DolrusError;
use common_filesystem::VirtualPath;
use emulation_common_disc::{DiscFormat, DiscHeader};
use emulation_gamecube_loader::{GameCubeProgramLoadRequest, GameCubeProgramLoader};
use emulation_wii_loader::{WiiPartitionDecryptionKeys, WiiProgramLoadRequest, WiiProgramLoader};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct HeadlessGcWiiDiscInspectionRequest {
    disc_file_path: String,
    gamecube_ipl_file_path: Option<String>,
    inspection_json_file_path: Option<String>,
    wii_partition_decryption_keys: WiiPartitionDecryptionKeys,
}

impl HeadlessGcWiiDiscInspectionRequest {
    pub(crate) fn new(disc_file_path: String) -> Self {
        Self {
            disc_file_path,
            gamecube_ipl_file_path: None,
            inspection_json_file_path: None,
            wii_partition_decryption_keys: WiiPartitionDecryptionKeys::new(),
        }
    }

    pub(crate) fn with_gamecube_ipl_file_path(
        mut self,
        gamecube_ipl_file_path: String,
    ) -> Self {
        self.gamecube_ipl_file_path = Some(gamecube_ipl_file_path);
        self
    }

    pub(crate) fn with_inspection_json_file_path(
        mut self,
        inspection_json_file_path: String,
    ) -> Self {
        self.inspection_json_file_path = Some(inspection_json_file_path);
        self
    }

    pub(crate) fn with_wii_common_key(
        mut self,
        common_key_index: u8,
        common_key_bytes: [u8; 16],
    ) -> Self {
        self.wii_partition_decryption_keys = self
            .wii_partition_decryption_keys
            .clone()
            .with_common_key(common_key_index, common_key_bytes);
        self
    }

    pub(crate) fn disc_file_path(&self) -> &str {
        &self.disc_file_path
    }

    pub(crate) fn gamecube_ipl_file_path(&self) -> Option<&str> {
        self.gamecube_ipl_file_path.as_deref()
    }

    pub(crate) fn inspection_json_file_path(&self) -> Option<&str> {
        self.inspection_json_file_path.as_deref()
    }

    pub(crate) fn wii_partition_decryption_keys(&self) -> &WiiPartitionDecryptionKeys {
        &self.wii_partition_decryption_keys
    }
}

pub(crate) fn inspect_gc_wii_disc_and_format_output(inspection_request: &HeadlessGcWiiDiscInspectionRequest) -> Result<String, DolrusError> {
    let disc_bytes = read_binary_file(inspection_request.disc_file_path(), "GC/Wii disc file")?;
    let disc_header = DiscHeader::parse(&disc_bytes)?;

    match disc_header.format() {
        DiscFormat::GameCubeOpticalDisc => inspect_gamecube_disc(inspection_request, &disc_header, &disc_bytes),
        DiscFormat::WiiOpticalDisc => inspect_wii_disc(inspection_request, &disc_header, &disc_bytes),
    }
}

fn inspect_gamecube_disc(
    inspection_request: &HeadlessGcWiiDiscInspectionRequest,
    disc_header: &DiscHeader,
    disc_bytes: &[u8],
) -> Result<String, DolrusError> {
    if !inspection_request
        .wii_partition_decryption_keys()
        .common_keys()
        .is_empty()
    {
        return Err(DolrusError::new("app-headless --wii-common-key only applies to Wii optical discs"));
    }

    let mut load_request = GameCubeProgramLoadRequest::new(VirtualPath::new(inspection_request.disc_file_path()), disc_bytes);
    let gamecube_ipl_bytes = inspection_request
        .gamecube_ipl_file_path()
        .map(|ipl_file_path| read_binary_file(ipl_file_path, "GameCube IPL file"))
        .transpose()?;
    if let (Some(gamecube_ipl_file_path), Some(gamecube_ipl_bytes)) = (inspection_request.gamecube_ipl_file_path(), gamecube_ipl_bytes.as_deref()) {
        load_request = load_request.with_ipl_bytes(VirtualPath::new(gamecube_ipl_file_path), gamecube_ipl_bytes);
    }

    let load_report = GameCubeProgramLoader::build_load_report(load_request)?;
    let disc_identity = load_report.disc_identity();
    let disc_boot_metadata = load_report.disc_boot_metadata();
    let main_dol_image = load_report.main_dol_image();
    let ipl_bootstrap_byte_count = load_report
        .ipl_bootstrap_image()
        .map(|ipl_bootstrap_image| ipl_bootstrap_image.byte_count())
        .unwrap_or(0);
    let inspection_artifact = HeadlessGcWiiDiscInspectionArtifact {
        capture_format_version: 1,
        console_name: "GameCube",
        disc_file_path: inspection_request.disc_file_path().to_owned(),
        disc_format: format_disc_format(disc_header.format()),
        disc_byte_count: disc_bytes.len(),
        header: HeadlessGcWiiDiscHeaderInspectionArtifact {
            disc_id: disc_header.disc_id_text().to_owned(),
            game_title: disc_header.game_title_text().to_owned(),
            disc_number: disc_header.disc_number(),
            disc_version: disc_header.disc_version(),
            audio_streaming_enabled: disc_header.audio_streaming_enabled(),
            streaming_buffer_size: disc_header.streaming_buffer_size(),
        },
        boot: HeadlessGcWiiDiscBootInspectionArtifact {
            boot_path: format!("{:?}", load_report.boot_path()),
            game_code: disc_identity.game_code().to_owned(),
            region_code: disc_identity.region_code().to_string(),
            maker_code: disc_identity.maker_code().to_owned(),
        },
        gamecube: Some(HeadlessGameCubeDiscInspectionArtifact {
            apploader: HeadlessGcWiiDiscApploaderInspectionArtifact {
                offset_hex: format_hex_u64(disc_boot_metadata.apploader_offset_bytes()),
                absolute_offset_hex: None,
                build_date: disc_boot_metadata.apploader_build_date_text().to_owned(),
                entry_point_address_hex: format_hex_u32(disc_boot_metadata.apploader_entry_point_address()),
                code_byte_count: disc_boot_metadata.apploader_code_size_bytes(),
                trailer_byte_count: disc_boot_metadata.apploader_trailer_size_bytes(),
                total_byte_count: disc_boot_metadata.apploader_total_byte_count(),
            },
            main_dol: HeadlessGcWiiDiscMainDolInspectionArtifact {
                entry_point_address_hex: format_hex_u32(main_dol_image.entry_point_address()),
                section_count: main_dol_image.sections().len(),
                image_byte_count: main_dol_image.byte_count(),
                bss_start_address_hex: format_hex_u32(main_dol_image.bss_start_address()),
                bss_byte_count: main_dol_image.bss_byte_count(),
            },
            fst: HeadlessGcWiiDiscFstInspectionArtifact {
                offset_hex: format_hex_u64(disc_boot_metadata.fst_offset_bytes()),
                absolute_offset_hex: None,
                size_byte_count: disc_boot_metadata.fst_size_bytes(),
                maximum_size_byte_count: disc_boot_metadata.fst_maximum_size_bytes(),
            },
            ipl: HeadlessGameCubeIplInspectionArtifact {
                provided: load_report.ipl_image().is_some(),
                ipl_path: load_report
                    .ipl_metadata()
                    .map(|ipl_metadata| ipl_metadata.source_path().as_str().to_owned()),
                ipl_byte_count: load_report
                    .ipl_metadata()
                    .map_or(0, |ipl_metadata| ipl_metadata.byte_count()),
                bootstrap_byte_count: ipl_bootstrap_byte_count,
                apploader_handoff_state_available: load_report.ipl_apploader_handoff_state().is_some(),
            },
        }),
        wii: None,
    };
    let inspection_output = maybe_write_inspection_json_artifact(inspection_request.inspection_json_file_path(), &inspection_artifact)?;

    Ok(format!(
        "Dolrus headless GC/Wii disc inspection completed.\ndisc path={}\nformat={} bytes={}\nheader id={} title={} disc-number={} version={} audio-streaming={} stream-buffer-size={}\ngamecube boot={:?} game-code={} region={} maker={}\ngamecube apploader offset={} build-date={} entry={} code-bytes={} trailer-bytes={} total-bytes={}\ngamecube main-dol entry={} sections={} image-bytes={} bss-start={} bss-bytes={}\ngamecube fst offset={} size={} max-size={}\ngamecube ipl provided={} path={} bytes={} bootstrap-bytes={} handoff={}{}",
        inspection_request.disc_file_path(),
        format_disc_format(disc_header.format()),
        disc_bytes.len(),
        disc_header.disc_id_text(),
        disc_header.game_title_text(),
        disc_header.disc_number(),
        disc_header.disc_version(),
        format_yes_no(disc_header.audio_streaming_enabled()),
        disc_header.streaming_buffer_size(),
        load_report.boot_path(),
        disc_identity.game_code(),
        disc_identity.region_code(),
        disc_identity.maker_code(),
        format_hex_u64(disc_boot_metadata.apploader_offset_bytes()),
        disc_boot_metadata.apploader_build_date_text(),
        format_hex_u32(disc_boot_metadata.apploader_entry_point_address()),
        disc_boot_metadata.apploader_code_size_bytes(),
        disc_boot_metadata.apploader_trailer_size_bytes(),
        disc_boot_metadata.apploader_total_byte_count(),
        format_hex_u32(main_dol_image.entry_point_address()),
        main_dol_image.sections().len(),
        main_dol_image.byte_count(),
        format_hex_u32(main_dol_image.bss_start_address()),
        main_dol_image.bss_byte_count(),
        format_hex_u64(disc_boot_metadata.fst_offset_bytes()),
        format_hex_u32(disc_boot_metadata.fst_size_bytes()),
        format_hex_u32(disc_boot_metadata.fst_maximum_size_bytes()),
        format_yes_no(load_report.ipl_image().is_some()),
        load_report
            .ipl_metadata()
            .map_or("none", |ipl_metadata| ipl_metadata.source_path().as_str()),
        load_report
            .ipl_metadata()
            .map_or(0, |ipl_metadata| ipl_metadata.byte_count()),
        ipl_bootstrap_byte_count,
        format_yes_no(load_report.ipl_apploader_handoff_state().is_some()),
        inspection_output,
    ))
}

fn inspect_wii_disc(
    inspection_request: &HeadlessGcWiiDiscInspectionRequest,
    disc_header: &DiscHeader,
    disc_bytes: &[u8],
) -> Result<String, DolrusError> {
    if inspection_request.gamecube_ipl_file_path().is_some() {
        return Err(DolrusError::new("app-headless --gamecube-ipl-file only applies to GameCube optical discs"));
    }

    let mut load_request = WiiProgramLoadRequest::new(VirtualPath::new(inspection_request.disc_file_path()), disc_bytes);
    if !inspection_request
        .wii_partition_decryption_keys()
        .common_keys()
        .is_empty()
    {
        load_request = load_request.with_partition_decryption_keys(inspection_request.wii_partition_decryption_keys().clone());
    }

    let load_report = WiiProgramLoader::build_load_report(load_request)?;
    let disc_identity = load_report.disc_identity();
    let data_partition_metadata = load_report.data_partition_metadata();
    let partition_header = data_partition_metadata.partition_header();
    let title_ticket = data_partition_metadata.partition_ticket();
    let common_key_indexes = format_common_key_indexes(inspection_request.wii_partition_decryption_keys());

    let (decrypted_partition_lines, decrypted_apploader, decrypted_main_dol, decrypted_fst) = match load_report.decrypted_partition_boot_metadata() {
        Some(boot_metadata) => {
            let main_dol_image = load_report
                .main_dol_image()
                .ok_or_else(|| DolrusError::new("app-headless expected a typed Wii main DOL image after decrypted boot metadata became available"))?;
            (
                format!(
                    "\nwii decrypted-data available=yes common-key-indexes={}\nwii apploader offset={} absolute-offset={} build-date={} entry={} code-bytes={} trailer-bytes={} total-bytes={}\nwii main-dol entry={} sections={} image-bytes={} bss-start={} bss-bytes={}\nwii fst offset={} absolute-offset={} size={} max-size={}",
                    common_key_indexes,
                    format_hex_u64(boot_metadata.apploader_offset_bytes()),
                    format_hex_u64(boot_metadata.apploader_absolute_offset_bytes()),
                    boot_metadata.apploader_build_date_text(),
                    format_hex_u32(boot_metadata.apploader_entry_point_address()),
                    boot_metadata.apploader_code_size_bytes(),
                    boot_metadata.apploader_trailer_size_bytes(),
                    boot_metadata.apploader_total_byte_count(),
                    format_hex_u32(main_dol_image.entry_point_address()),
                    main_dol_image.sections().len(),
                    main_dol_image.byte_count(),
                    format_hex_u32(main_dol_image.bss_start_address()),
                    main_dol_image.bss_byte_count(),
                    format_hex_u64(boot_metadata.fst_offset_bytes()),
                    format_hex_u64(boot_metadata.fst_absolute_offset_bytes()),
                    format_hex_u32(boot_metadata.fst_size_bytes()),
                    format_hex_u32(boot_metadata.fst_maximum_size_bytes()),
                ),
                Some(HeadlessGcWiiDiscApploaderInspectionArtifact {
                    offset_hex: format_hex_u64(boot_metadata.apploader_offset_bytes()),
                    absolute_offset_hex: Some(format_hex_u64(boot_metadata.apploader_absolute_offset_bytes())),
                    build_date: boot_metadata.apploader_build_date_text().to_owned(),
                    entry_point_address_hex: format_hex_u32(boot_metadata.apploader_entry_point_address()),
                    code_byte_count: boot_metadata.apploader_code_size_bytes(),
                    trailer_byte_count: boot_metadata.apploader_trailer_size_bytes(),
                    total_byte_count: boot_metadata.apploader_total_byte_count(),
                }),
                Some(HeadlessGcWiiDiscMainDolInspectionArtifact {
                    entry_point_address_hex: format_hex_u32(main_dol_image.entry_point_address()),
                    section_count: main_dol_image.sections().len(),
                    image_byte_count: main_dol_image.byte_count(),
                    bss_start_address_hex: format_hex_u32(main_dol_image.bss_start_address()),
                    bss_byte_count: main_dol_image.bss_byte_count(),
                }),
                Some(HeadlessGcWiiDiscFstInspectionArtifact {
                    offset_hex: format_hex_u64(boot_metadata.fst_offset_bytes()),
                    absolute_offset_hex: Some(format_hex_u64(boot_metadata.fst_absolute_offset_bytes())),
                    size_byte_count: boot_metadata.fst_size_bytes(),
                    maximum_size_byte_count: boot_metadata.fst_maximum_size_bytes(),
                }),
            )
        }
        None => (
            format!("\nwii decrypted-data available=no common-key-indexes={}", common_key_indexes),
            None,
            None,
            None,
        ),
    };
    let inspection_artifact = HeadlessGcWiiDiscInspectionArtifact {
        capture_format_version: 1,
        console_name: "Wii",
        disc_file_path: inspection_request.disc_file_path().to_owned(),
        disc_format: format_disc_format(disc_header.format()),
        disc_byte_count: disc_bytes.len(),
        header: HeadlessGcWiiDiscHeaderInspectionArtifact {
            disc_id: disc_header.disc_id_text().to_owned(),
            game_title: disc_header.game_title_text().to_owned(),
            disc_number: disc_header.disc_number(),
            disc_version: disc_header.disc_version(),
            audio_streaming_enabled: disc_header.audio_streaming_enabled(),
            streaming_buffer_size: disc_header.streaming_buffer_size(),
        },
        boot: HeadlessGcWiiDiscBootInspectionArtifact {
            boot_path: format!("{:?}", load_report.boot_path()),
            game_code: disc_identity.game_code().to_owned(),
            region_code: disc_identity.region_code().to_string(),
            maker_code: disc_identity.maker_code().to_owned(),
        },
        gamecube: None,
        wii: Some(HeadlessWiiDiscInspectionArtifact {
            data_partition: HeadlessWiiDataPartitionInspectionArtifact {
                partition_group_index: data_partition_metadata.partition_group_index(),
                partition_index_within_group: data_partition_metadata.partition_index_within_group(),
                partition_table_entry_offset_hex: format_hex_u64(data_partition_metadata.partition_table_entry_offset_bytes()),
                partition_offset_hex: format_hex_u64(data_partition_metadata.partition_offset_bytes()),
                data_offset_hex: format_hex_u64(data_partition_metadata.partition_data_absolute_offset_bytes()),
                data_byte_count: partition_header.data_size_bytes(),
                title_id_hex: format_hex_u64(title_ticket.title_id()),
                common_key_index: title_ticket.common_key_index(),
            },
            decrypted_data_available: load_report.decrypted_partition_boot_metadata().is_some(),
            common_key_indexes: inspection_request
                .wii_partition_decryption_keys()
                .common_keys()
                .iter()
                .map(|common_key| common_key.index())
                .collect(),
            apploader: decrypted_apploader,
            main_dol: decrypted_main_dol,
            fst: decrypted_fst,
        }),
    };
    let inspection_output = maybe_write_inspection_json_artifact(inspection_request.inspection_json_file_path(), &inspection_artifact)?;

    Ok(format!(
        "Dolrus headless GC/Wii disc inspection completed.\ndisc path={}\nformat={} bytes={}\nheader id={} title={} disc-number={} version={} audio-streaming={} stream-buffer-size={}\nwii boot={:?} game-code={} region={} maker={}\nwii data-partition group={} index={} table-entry-offset={} partition-offset={} data-offset={} data-bytes={} title-id={} common-key-index={}{}{}",
        inspection_request.disc_file_path(),
        format_disc_format(disc_header.format()),
        disc_bytes.len(),
        disc_header.disc_id_text(),
        disc_header.game_title_text(),
        disc_header.disc_number(),
        disc_header.disc_version(),
        format_yes_no(disc_header.audio_streaming_enabled()),
        disc_header.streaming_buffer_size(),
        load_report.boot_path(),
        disc_identity.game_code(),
        disc_identity.region_code(),
        disc_identity.maker_code(),
        data_partition_metadata.partition_group_index(),
        data_partition_metadata.partition_index_within_group(),
        format_hex_u64(data_partition_metadata.partition_table_entry_offset_bytes()),
        format_hex_u64(data_partition_metadata.partition_offset_bytes()),
        format_hex_u64(data_partition_metadata.partition_data_absolute_offset_bytes()),
        partition_header.data_size_bytes(),
        format_hex_u64(title_ticket.title_id()),
        title_ticket.common_key_index(),
        decrypted_partition_lines,
        inspection_output,
    ))
}

fn read_binary_file(
    file_path: &str,
    file_description: &str,
) -> Result<Vec<u8>, DolrusError> {
    fs::read(Path::new(file_path)).map_err(|error| DolrusError::new(format!("app-headless could not read {file_description} '{file_path}': {error}")))
}

#[cfg(test)]
mod tests;
