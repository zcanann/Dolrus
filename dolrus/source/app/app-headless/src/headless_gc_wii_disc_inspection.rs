use std::fs;
use std::path::Path;

use common_errors::DolrusError;
use common_filesystem::VirtualPath;
use emulation_common_disc::{DiscFormat, DiscHeader};
use emulation_gamecube_loader::{GameCubeProgramLoadRequest, GameCubeProgramLoader};
use emulation_wii_loader::{WiiPartitionDecryptionKeys, WiiProgramLoadRequest, WiiProgramLoader};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct HeadlessGcWiiDiscInspectionRequest {
    disc_file_path: String,
    gamecube_ipl_file_path: Option<String>,
    wii_partition_decryption_keys: WiiPartitionDecryptionKeys,
}

impl HeadlessGcWiiDiscInspectionRequest {
    pub(crate) fn new(disc_file_path: String) -> Self {
        Self {
            disc_file_path,
            gamecube_ipl_file_path: None,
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

    Ok(format!(
        "Dolrus headless GC/Wii disc inspection completed.\ndisc path={}\nformat={} bytes={}\nheader id={} title={} disc-number={} version={} audio-streaming={} stream-buffer-size={}\ngamecube boot={:?} game-code={} region={} maker={}\ngamecube apploader offset={} build-date={} entry={} code-bytes={} trailer-bytes={} total-bytes={}\ngamecube main-dol entry={} sections={} image-bytes={} bss-start={} bss-bytes={}\ngamecube fst offset={} size={} max-size={}\ngamecube ipl provided={} path={} bytes={} bootstrap-bytes={} handoff={}",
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

    let decrypted_partition_lines = match load_report.decrypted_partition_boot_metadata() {
        Some(boot_metadata) => {
            let main_dol_image = load_report
                .main_dol_image()
                .ok_or_else(|| DolrusError::new("app-headless expected a typed Wii main DOL image after decrypted boot metadata became available"))?;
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
            )
        }
        None => format!("\nwii decrypted-data available=no common-key-indexes={}", common_key_indexes),
    };

    Ok(format!(
        "Dolrus headless GC/Wii disc inspection completed.\ndisc path={}\nformat={} bytes={}\nheader id={} title={} disc-number={} version={} audio-streaming={} stream-buffer-size={}\nwii boot={:?} game-code={} region={} maker={}\nwii data-partition group={} index={} table-entry-offset={} partition-offset={} data-offset={} data-bytes={} title-id={} common-key-index={}{}",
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
    ))
}

fn read_binary_file(
    file_path: &str,
    file_description: &str,
) -> Result<Vec<u8>, DolrusError> {
    fs::read(Path::new(file_path)).map_err(|error| DolrusError::new(format!("app-headless could not read {file_description} '{file_path}': {error}")))
}

fn format_disc_format(disc_format: DiscFormat) -> &'static str {
    match disc_format {
        DiscFormat::GameCubeOpticalDisc => "GameCubeOpticalDisc",
        DiscFormat::WiiOpticalDisc => "WiiOpticalDisc",
    }
}

fn format_common_key_indexes(wii_partition_decryption_keys: &WiiPartitionDecryptionKeys) -> String {
    if wii_partition_decryption_keys.common_keys().is_empty() {
        return String::from("none");
    }

    wii_partition_decryption_keys
        .common_keys()
        .iter()
        .map(|common_key| common_key.index().to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn format_hex_u32(value: u32) -> String {
    format!("0x{value:08X}")
}

fn format_hex_u64(value: u64) -> String {
    format!("0x{value:08X}")
}

fn format_yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use emulation_common_disc::DISC_HEADER_REQUIRED_BYTE_COUNT;
    use emulation_wii_loader::wii_synthetic_disc_fixture::{WiiEncryptedPartitionBootMetadataFixture, build_wii_disc_bytes};

    use super::{HeadlessGcWiiDiscInspectionRequest, inspect_gc_wii_disc_and_format_output};

    #[test]
    fn inspects_gamecube_discs_without_booting_a_machine() {
        let temporary_directory = create_temporary_media_directory("gc-inspect");
        let disc_file_path = temporary_directory.join("zelda.gcm");
        fs::write(&disc_file_path, build_gamecube_disc_bytes(*b"GZLE01", "The Wind Waker")).unwrap();

        let formatted_output = inspect_gc_wii_disc_and_format_output(&HeadlessGcWiiDiscInspectionRequest::new(disc_file_path.display().to_string())).unwrap();

        assert!(formatted_output.contains("Dolrus headless GC/Wii disc inspection completed."));
        assert!(formatted_output.contains(&format!("disc path={}", disc_file_path.display())));
        assert!(formatted_output.contains("format=GameCubeOpticalDisc"));
        assert!(formatted_output.contains("gamecube boot=OpticalDisc"));
        assert!(formatted_output.contains("gamecube apploader offset=0x00002440"));
        assert!(formatted_output.contains("gamecube main-dol entry=0x80003100"));
        assert!(formatted_output.contains("gamecube ipl provided=no path=none"));

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    #[test]
    fn inspects_wii_discs_with_decrypted_partition_metadata_when_common_keys_are_provided() {
        let temporary_directory = create_temporary_media_directory("wii-inspect");
        let disc_file_path = temporary_directory.join("galaxy.iso");
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(WiiEncryptedPartitionBootMetadataFixture::new(
                common_key_bytes,
                title_key_bytes,
                0x0001_0000_524D_4745,
                1,
            )),
        );
        fs::write(&disc_file_path, disc_bytes).unwrap();

        let formatted_output = inspect_gc_wii_disc_and_format_output(
            &HeadlessGcWiiDiscInspectionRequest::new(disc_file_path.display().to_string()).with_wii_common_key(1, common_key_bytes),
        )
        .unwrap();

        assert!(formatted_output.contains("format=WiiOpticalDisc"));
        assert!(formatted_output.contains("wii data-partition group=0 index=0"));
        assert!(formatted_output.contains("wii decrypted-data available=yes common-key-indexes=1"));
        assert!(formatted_output.contains("wii apploader offset=0x00002440 absolute-offset=0x00072440 build-date=2006/08/10"));
        assert!(formatted_output.contains("wii main-dol entry=0x80003100"));
        assert!(formatted_output.contains("wii fst offset=0x00004000 absolute-offset=0x00074000"));

        fs::remove_dir_all(&temporary_directory).unwrap();
    }

    fn create_temporary_media_directory(test_name: &str) -> PathBuf {
        let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let temporary_directory = std::env::temp_dir().join(format!(
            "dolrus-app-headless-gc-wii-disc-inspection-{test_name}-{}-{unique_suffix}",
            std::process::id()
        ));

        if temporary_directory.exists() {
            fs::remove_dir_all(&temporary_directory).unwrap();
        }
        fs::create_dir_all(&temporary_directory).unwrap();

        temporary_directory
    }

    fn build_gamecube_disc_bytes(
        disc_id_bytes: [u8; 6],
        game_title_text: &str,
    ) -> Vec<u8> {
        let mut disc_bytes = vec![0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
        disc_bytes[..disc_id_bytes.len()].copy_from_slice(&disc_id_bytes);
        disc_bytes[0x06] = 1;
        disc_bytes[0x07] = 2;
        disc_bytes[0x08] = 1;
        disc_bytes[0x09] = 4;
        disc_bytes[0x1C..0x20].copy_from_slice(&0xC233_9F3Du32.to_be_bytes());
        let game_title_bytes = game_title_text.as_bytes();
        disc_bytes[0x20..0x20 + game_title_bytes.len()].copy_from_slice(game_title_bytes);
        write_gamecube_boot_metadata(&mut disc_bytes);
        disc_bytes
    }

    fn write_gamecube_boot_metadata(disc_bytes: &mut Vec<u8>) {
        let main_dol_bytes = build_sample_main_dol_bytes();
        let apploader_total_byte_count = 0x18A0usize;
        let required_disc_byte_count = (0x2440 + apploader_total_byte_count)
            .max(0x4000 + 0x500)
            .max(0x3000 + main_dol_bytes.len());
        if disc_bytes.len() < required_disc_byte_count {
            disc_bytes.resize(required_disc_byte_count, 0);
        }

        write_big_endian_u32(disc_bytes, 0x420, 0x3000);
        write_big_endian_u32(disc_bytes, 0x424, 0x4000);
        write_big_endian_u32(disc_bytes, 0x428, 0x500);
        write_big_endian_u32(disc_bytes, 0x42C, 0x900);
        disc_bytes[0x2440..0x2450].copy_from_slice(&[
            b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
        ]);
        write_big_endian_u32(disc_bytes, 0x2450, 0x8120_0000);
        write_big_endian_u32(disc_bytes, 0x2454, 0x1800);
        write_big_endian_u32(disc_bytes, 0x2458, 0x80);
        write_synthetic_apploader_body_bytes(disc_bytes, 0x2460, 0x1800, 0x80);
        disc_bytes[0x3000..0x3000 + main_dol_bytes.len()].copy_from_slice(&main_dol_bytes);
    }

    fn build_sample_main_dol_bytes() -> Vec<u8> {
        let mut dol_bytes = vec![0; 0x14E];
        write_big_endian_u32(&mut dol_bytes, 0x00, 0x100);
        write_big_endian_u32(&mut dol_bytes, 0x1C, 0x148);
        write_big_endian_u32(&mut dol_bytes, 0x48, 0x8000_3100);
        write_big_endian_u32(&mut dol_bytes, 0x64, 0x8000_3200);
        write_big_endian_u32(&mut dol_bytes, 0x90, 0x48);
        write_big_endian_u32(&mut dol_bytes, 0xAC, 6);
        write_big_endian_u32(&mut dol_bytes, 0xD8, 0x8000_3300);
        write_big_endian_u32(&mut dol_bytes, 0xDC, 0x20);
        write_big_endian_u32(&mut dol_bytes, 0xE0, 0x8000_3100);
        dol_bytes[0x100..0x148].copy_from_slice(&build_sample_text_section_bytes());
        dol_bytes[0x148..0x14E].copy_from_slice(&[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
        dol_bytes
    }

    fn build_sample_text_section_bytes() -> [u8; 0x48] {
        let mut text_section_bytes = [0; 0x48];
        for (instruction_offset, instruction_word) in [
            (0x00usize, 0x7D88_02A6u32),
            (0x04, 0x3C20_816F),
            (0x08, 0x6021_FFF0),
            (0x0C, 0x3861_0010),
            (0x10, 0x6464_0001),
            (0x14, 0x6084_2345),
            (0x18, 0x3CC0_8000),
            (0x1C, 0x60C6_31FC),
            (0x20, 0x9486_0004),
            (0x24, 0x3906_FFFC),
            (0x28, 0x84E8_0004),
            (0x2C, 0x7CCB_3378),
            (0x30, 0x8D2B_0004),
            (0x34, 0x9D2B_0001),
            (0x38, 0xA546_0004),
            (0x3C, 0xB543_0002),
            (0x40, 0x7D88_03A6),
            (0x44, 0x4E80_0020),
        ] {
            write_big_endian_u32(&mut text_section_bytes, instruction_offset, instruction_word);
        }
        text_section_bytes
    }

    fn write_synthetic_apploader_body_bytes(
        disc_bytes: &mut [u8],
        apploader_code_offset: usize,
        apploader_code_size_bytes: usize,
        apploader_trailer_size_bytes: usize,
    ) {
        for apploader_code_byte_index in 0..apploader_code_size_bytes {
            disc_bytes[apploader_code_offset + apploader_code_byte_index] = (apploader_code_byte_index % u8::MAX as usize) as u8;
        }

        for (instruction_offset, instruction_word) in [
            (0x00usize, 0x3CE0_8120u32),
            (0x04, 0x60E7_0040),
            (0x08, 0x3D00_8120),
            (0x0C, 0x6108_0060),
            (0x10, 0x3D20_8120),
            (0x14, 0x6129_00A0),
            (0x18, 0x90E3_0000),
            (0x1C, 0x9104_0000),
            (0x20, 0x9125_0000),
            (0x24, 0x4E80_0020),
            (0x40, 0x4E80_0020),
            (0x60, 0x3CC0_8000),
            (0x64, 0x60C6_3100),
            (0x68, 0x90C3_0000),
            (0x6C, 0x38E0_0030),
            (0x70, 0x90E4_0000),
            (0x74, 0x3900_0C00),
            (0x78, 0x9105_0000),
            (0x7C, 0x3D20_8000),
            (0x80, 0x6129_4004),
            (0x84, 0x3D40_8120),
            (0x88, 0x614A_0098),
            (0x8C, 0x9149_0000),
            (0x90, 0x3860_0001),
            (0x94, 0x4E80_0020),
            (0x98, 0x3860_0000),
            (0x9C, 0x4E80_0020),
            (0xA0, 0x3C60_8000),
            (0xA4, 0x6063_3100),
            (0xA8, 0x4E80_0020),
        ] {
            write_big_endian_u32(disc_bytes, apploader_code_offset + instruction_offset, instruction_word);
        }

        let apploader_trailer_offset = apploader_code_offset + apploader_code_size_bytes;
        for apploader_trailer_byte_index in 0..apploader_trailer_size_bytes {
            disc_bytes[apploader_trailer_offset + apploader_trailer_byte_index] = 0xC0 | ((apploader_trailer_byte_index % 0x20) as u8);
        }
    }

    fn write_big_endian_u32(
        destination_bytes: &mut [u8],
        offset: usize,
        value: u32,
    ) {
        destination_bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }
}
