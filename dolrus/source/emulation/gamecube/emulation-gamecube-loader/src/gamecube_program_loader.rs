use common_errors::DolrusError;
use emulation_common_disc::DiscFormat;
use emulation_common_loader::{
    GcWiiExecutableDolImage, GcWiiOpticalDiscLoader, GcWiiReservedMem1Region, validate_gc_wii_boot_region_layout, validate_gc_wii_main_dol_mem1_reservations,
    validate_gc_wii_staged_mem1_reservations,
};
use emulation_powerpc_gekko::GekkoModel;

use crate::{
    GameCubeApploaderBootstrapImage, GameCubeApploaderImage, GameCubeBootPath, GameCubeDiscBootMetadata, GameCubeDiscIdentity,
    GameCubeIplApploaderHandoffState, GameCubeIplBootstrapImage, GameCubeIplImage, GameCubeIplLoadMetadata, GameCubeOpticalDiscImage,
    GameCubeProgramLoadReport, GameCubeProgramLoadRequest,
};

#[derive(Debug, Default)]
pub struct GameCubeProgramLoader;

const GAMECUBE_PROGRAM_LOADER_APPLOADER_REPORT_SURFACE_START_ADDRESS: u32 = 0x8130_0000;
const GAMECUBE_PROGRAM_LOADER_APPLOADER_REPORT_SURFACE_BYTE_COUNT: u32 = 0x10;

impl GameCubeProgramLoader {
    /// Validates GameCube optical-disc media and optional IPL bytes, then captures boot metadata for future machine bring-up.
    pub fn build_load_report(load_request: GameCubeProgramLoadRequest<'_>) -> Result<GameCubeProgramLoadReport, DolrusError> {
        let disc_load_report = GcWiiOpticalDiscLoader::build_load_report(load_request.to_optical_disc_load_request())?;
        if disc_load_report.disc_layout().format != DiscFormat::GameCubeOpticalDisc {
            return Err(DolrusError::new(
                "gamecube program loader requires a GameCube optical disc but received a Wii optical disc",
            ));
        }

        let disc_identity = GameCubeDiscIdentity::from_disc_header(disc_load_report.disc_header())?;
        let disc_boot_metadata = GameCubeDiscBootMetadata::parse(load_request.disc_bytes())?;
        let apploader_image = read_apploader_image(load_request.disc_bytes(), disc_boot_metadata.apploader())?;
        let apploader_bootstrap_image = GameCubeApploaderBootstrapImage::from_disc_image(&apploader_image)?;
        let main_dol_image = read_main_dol_image(load_request.disc_bytes(), disc_boot_metadata.main_dol_offset_bytes())?;
        validate_gc_wii_boot_region_layout(
            "gamecube program loader",
            disc_boot_metadata.main_dol_offset_bytes(),
            Some(main_dol_image.byte_count() as u64),
            disc_boot_metadata.fst_offset_bytes(),
            disc_boot_metadata.fst_size_bytes(),
            disc_boot_metadata.fst_maximum_size_bytes(),
            disc_boot_metadata.apploader_offset_bytes(),
            disc_boot_metadata.apploader_total_byte_count(),
        )?;
        let boot_path = match load_request.ipl_bytes() {
            Some(_) => GameCubeBootPath::IplThenOpticalDisc,
            None => GameCubeBootPath::OpticalDisc,
        };
        let ipl_image = match (load_request.ipl_source_path(), load_request.ipl_bytes()) {
            (Some(ipl_source_path), Some(ipl_bytes)) => Some(GameCubeIplImage::new(
                GameCubeIplLoadMetadata::new(ipl_source_path.clone(), ipl_bytes.len()),
                ipl_bytes.to_vec(),
            )),
            (None, None) => None,
            (Some(_), None) | (None, Some(_)) => {
                return Err(DolrusError::new(
                    "gamecube program loader expected IPL source path and bytes to either both be present or both be absent",
                ));
            }
        };
        let ipl_bootstrap_image = match ipl_image.as_ref() {
            Some(ipl_image) => Some(GameCubeIplBootstrapImage::from_ipl_image(ipl_image)?),
            None => None,
        };
        let ipl_apploader_handoff_state = ipl_image
            .as_ref()
            .map(|_| GameCubeIplApploaderHandoffState::from_disc_region_code_and_disc_bytes(disc_identity.region_code(), load_request.disc_bytes()))
            .transpose()?;
        let reserved_regions = build_gamecube_main_dol_mem1_reservations(ipl_apploader_handoff_state.as_ref())?;
        validate_gamecube_apploader_bootstrap_mem1_reservations(&apploader_bootstrap_image, &reserved_regions)?;
        validate_gc_wii_main_dol_mem1_reservations("gamecube program loader", &main_dol_image, &reserved_regions)?;

        Ok(GameCubeProgramLoadReport::new(
            boot_path,
            disc_load_report,
            GameCubeOpticalDiscImage::new(load_request.disc_bytes().to_vec()),
            disc_identity,
            disc_boot_metadata,
            apploader_image,
            apploader_bootstrap_image,
            main_dol_image,
            ipl_image,
            ipl_bootstrap_image,
            ipl_apploader_handoff_state,
            GekkoModel::new(),
        ))
    }
}

fn read_apploader_image(
    disc_bytes: &[u8],
    apploader_load_metadata: crate::GameCubeApploaderLoadMetadata,
) -> Result<GameCubeApploaderImage, DolrusError> {
    let apploader_start_offset = usize::try_from(apploader_load_metadata.offset_bytes()).map_err(|_| {
        DolrusError::new(format!(
            "gamecube program loader apploader offset {} does not fit in host usize",
            apploader_load_metadata.offset_bytes()
        ))
    })?;
    let apploader_byte_count = usize::try_from(apploader_load_metadata.total_byte_count()).map_err(|_| {
        DolrusError::new(format!(
            "gamecube program loader apploader byte count {} does not fit in host usize",
            apploader_load_metadata.total_byte_count()
        ))
    })?;
    let apploader_end_offset = apploader_start_offset
        .checked_add(apploader_byte_count)
        .ok_or_else(|| {
            DolrusError::new(format!(
                "gamecube program loader apploader byte range starting at {} with {} bytes overflowed host usize",
                apploader_load_metadata.offset_bytes(),
                apploader_load_metadata.total_byte_count()
            ))
        })?;

    Ok(GameCubeApploaderImage::new(
        apploader_load_metadata,
        disc_bytes[apploader_start_offset..apploader_end_offset].to_vec(),
    ))
}

fn read_main_dol_image(
    disc_bytes: &[u8],
    main_dol_offset_bytes: u64,
) -> Result<GcWiiExecutableDolImage, DolrusError> {
    let remaining_disc_byte_count = (disc_bytes.len() as u64)
        .checked_sub(main_dol_offset_bytes)
        .ok_or_else(|| {
            DolrusError::new(format!(
                "gamecube program loader main DOL offset {main_dol_offset_bytes} exceeds the disc image size {}",
                disc_bytes.len()
            ))
        })?;
    let main_dol_start_offset = usize::try_from(main_dol_offset_bytes).map_err(|_| {
        DolrusError::new(format!(
            "gamecube program loader main DOL offset {main_dol_offset_bytes} does not fit in host usize"
        ))
    })?;
    let remaining_disc_byte_count = usize::try_from(remaining_disc_byte_count).map_err(|_| {
        DolrusError::new(format!(
            "gamecube program loader remaining main DOL byte count {remaining_disc_byte_count} does not fit in host usize"
        ))
    })?;
    let main_dol_source_bytes = &disc_bytes[main_dol_start_offset..main_dol_start_offset + remaining_disc_byte_count];

    GcWiiExecutableDolImage::parse(main_dol_source_bytes)
}

fn build_gamecube_main_dol_mem1_reservations(
    ipl_apploader_handoff_state: Option<&GameCubeIplApploaderHandoffState>
) -> Result<Vec<GcWiiReservedMem1Region>, DolrusError> {
    let mut reserved_regions = vec![GcWiiReservedMem1Region::new(
        "retained apploader report surface",
        GAMECUBE_PROGRAM_LOADER_APPLOADER_REPORT_SURFACE_START_ADDRESS,
        GAMECUBE_PROGRAM_LOADER_APPLOADER_REPORT_SURFACE_BYTE_COUNT,
    )];

    let Some(ipl_apploader_handoff_state) = ipl_apploader_handoff_state else {
        return Ok(reserved_regions);
    };

    let boot_header_byte_count = u32::try_from(ipl_apploader_handoff_state.boot_header_block().bytes().len()).map_err(|_| {
        DolrusError::new(format!(
            "gamecube program loader could not represent retained IPL boot header size {} as u32",
            ipl_apploader_handoff_state.boot_header_block().bytes().len()
        ))
    })?;
    let bi2_byte_count = u32::try_from(ipl_apploader_handoff_state.bi2_block().bytes().len()).map_err(|_| {
        DolrusError::new(format!(
            "gamecube program loader could not represent retained IPL BI2 size {} as u32",
            ipl_apploader_handoff_state.bi2_block().bytes().len()
        ))
    })?;
    reserved_regions.push(GcWiiReservedMem1Region::new(
        "retained IPL boot header",
        ipl_apploader_handoff_state
            .boot_header_block()
            .main_ram_address(),
        boot_header_byte_count,
    ));
    reserved_regions.push(GcWiiReservedMem1Region::new(
        "retained IPL BI2",
        ipl_apploader_handoff_state.bi2_block().main_ram_address(),
        bi2_byte_count,
    ));
    for retained_low_memory_word in ipl_apploader_handoff_state.low_memory_words().iter().copied() {
        reserved_regions.push(GcWiiReservedMem1Region::new(
            format!("retained IPL low-memory word at 0x{:08X}", retained_low_memory_word.main_ram_address()),
            retained_low_memory_word.main_ram_address(),
            4,
        ));
    }

    Ok(reserved_regions)
}

fn validate_gamecube_apploader_bootstrap_mem1_reservations(
    apploader_bootstrap_image: &GameCubeApploaderBootstrapImage,
    reserved_regions: &[GcWiiReservedMem1Region],
) -> Result<(), DolrusError> {
    let bootstrap_byte_count = u32::try_from(apploader_bootstrap_image.byte_count()).map_err(|_| {
        DolrusError::new(format!(
            "gamecube program loader could not represent staged apploader bootstrap size {} as u32",
            apploader_bootstrap_image.byte_count()
        ))
    })?;
    validate_gc_wii_staged_mem1_reservations(
        "gamecube program loader",
        "apploader bootstrap image",
        apploader_bootstrap_image.load_address(),
        bootstrap_byte_count,
        reserved_regions,
    )
}

#[cfg(test)]
mod tests {
    use common_crypto::{DigestAlgorithm, DigestDescriptor};
    use common_filesystem::VirtualPath;
    use emulation_common_disc::{DISC_HEADER_REQUIRED_BYTE_COUNT, DiscFormat};

    use super::GameCubeProgramLoader;
    use crate::{GameCubeBootPath, GameCubeProgramLoadRequest};

    #[test]
    fn builds_gamecube_optical_disc_load_reports_without_ipl() {
        let disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
        let load_request = GameCubeProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes)
            .with_digest(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0xAB, 0xCD]));

        let load_report = GameCubeProgramLoader::build_load_report(load_request).unwrap();

        assert_eq!(load_report.boot_path(), GameCubeBootPath::OpticalDisc);
        assert_eq!(
            load_report
                .disc_load_report()
                .boot_image()
                .source_path()
                .as_str(),
            "games/zelda.gcm"
        );
        assert_eq!(load_report.disc_load_report().disc_layout().format, DiscFormat::GameCubeOpticalDisc);
        assert_eq!(load_report.optical_disc_image().byte_count(), disc_bytes.len());
        assert_eq!(load_report.optical_disc_image().read_bytes(0x3000, 4).unwrap(), &[0, 0, 0x01, 0]);
        assert_eq!(
            load_report.disc_load_report().disc_layout().digest,
            Some(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0xAB, 0xCD]))
        );
        assert_eq!(load_report.disc_identity().game_code(), "GZL");
        assert_eq!(load_report.disc_identity().region_code(), 'E');
        assert_eq!(load_report.disc_identity().maker_code(), "01");
        assert_eq!(load_report.disc_boot_metadata().main_dol_offset_bytes(), 0x3000);
        assert_eq!(load_report.disc_boot_metadata().fst_offset_bytes(), 0x4000);
        assert_eq!(load_report.disc_boot_metadata().fst_size_bytes(), 0x500);
        assert_eq!(load_report.disc_boot_metadata().fst_maximum_size_bytes(), 0x900);
        assert_eq!(load_report.disc_boot_metadata().apploader_offset_bytes(), 0x2440);
        assert_eq!(load_report.disc_boot_metadata().apploader_build_date_text(), "2006/08/10");
        assert_eq!(load_report.disc_boot_metadata().apploader_entry_point_address(), 0x8120_0000);
        assert_eq!(load_report.disc_boot_metadata().apploader_code_size_bytes(), 0x1800);
        assert_eq!(load_report.disc_boot_metadata().apploader_trailer_size_bytes(), 0x80);
        assert_eq!(load_report.disc_boot_metadata().apploader_total_byte_count(), 0x18A0);
        let apploader_image = load_report.apploader_image();
        assert_eq!(apploader_image.load_metadata(), load_report.disc_boot_metadata().apploader());
        assert_eq!(apploader_image.byte_count(), 0x18A0);
        assert_eq!(
            &apploader_image.bytes()[..0x20],
            &[
                b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0, 0x81, 0x20, 0x00, 0x00, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00, 0x00,
                0x80, 0x00, 0x00, 0x00, 0x00,
            ]
        );
        let apploader_bootstrap_image = load_report.apploader_bootstrap_image();
        assert_eq!(apploader_bootstrap_image.load_address(), 0x8120_0000);
        assert_eq!(apploader_bootstrap_image.entry_point_address(), 0x8120_0000);
        assert_eq!(apploader_bootstrap_image.byte_count(), 0x1880);
        assert_eq!(
            &apploader_bootstrap_image.bytes()[..0x20],
            &[
                0x3C, 0xE0, 0x81, 0x20, 0x60, 0xE7, 0x00, 0x40, 0x3D, 0x00, 0x81, 0x20, 0x61, 0x08, 0x00, 0x60, 0x3D, 0x20, 0x81, 0x20, 0x61, 0x29, 0x00, 0xA0,
                0x90, 0xE3, 0x00, 0x00, 0x91, 0x04, 0x00, 0x00,
            ]
        );
        assert_eq!(load_report.main_dol_image().entry_point_address(), 0x8000_3100);
        assert_eq!(load_report.main_dol_image().bss_start_address(), 0x8000_3300);
        assert_eq!(load_report.main_dol_image().bss_byte_count(), 0x20);
        assert_eq!(load_report.main_dol_image().byte_count(), 0x14E);
        assert_eq!(load_report.main_dol_image().sections().len(), 2);
        assert_eq!(load_report.main_dol_image().sections()[0].load_address(), 0x8000_3100);
        assert_eq!(load_report.main_dol_image().sections()[0].bytes(), &build_sample_text_section_bytes());
        assert_eq!(load_report.main_dol_image().sections()[1].load_address(), 0x8000_3200);
        assert_eq!(load_report.main_dol_image().sections()[1].bytes(), &[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
        assert!(load_report.ipl_image().is_none());
        assert!(load_report.ipl_metadata().is_none());
        assert!(load_report.ipl_apploader_handoff_state().is_none());
        assert_eq!(load_report.cpu_model().cache_line_bytes, 32);
    }

    #[test]
    fn builds_gamecube_load_reports_with_ipl_metadata() {
        let disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GM8E01", "Mario Kart");
        let expected_ipl_bootstrap_bytes = (0..0x100)
            .map(|byte_index| byte_index as u8)
            .collect::<Vec<u8>>();
        let ipl_bytes = build_raw_ipl_dump_bytes(&expected_ipl_bootstrap_bytes);
        let load_request = GameCubeProgramLoadRequest::new(VirtualPath::new("games/mariokart.gcm"), &disc_bytes)
            .with_ipl_bytes(VirtualPath::new("firmware/gc-ipl.bin"), &ipl_bytes);

        let load_report = GameCubeProgramLoader::build_load_report(load_request).unwrap();
        let ipl_image = load_report.ipl_image().unwrap();
        let ipl_bootstrap_image = load_report.ipl_bootstrap_image().unwrap();
        let ipl_apploader_handoff_state = load_report.ipl_apploader_handoff_state().unwrap();

        assert_eq!(load_report.boot_path(), GameCubeBootPath::IplThenOpticalDisc);
        assert_eq!(ipl_image.load_metadata().source_path().as_str(), "firmware/gc-ipl.bin");
        assert_eq!(ipl_image.load_metadata().byte_count(), 0x200);
        assert_eq!(ipl_image.byte_count(), 0x200);
        assert_eq!(ipl_image.bytes(), ipl_bytes);
        assert_eq!(load_report.ipl_metadata(), Some(ipl_image.load_metadata()));
        assert_eq!(ipl_bootstrap_image.load_address(), 0x8130_0000);
        assert_eq!(ipl_bootstrap_image.entry_point_address(), 0x8130_0000);
        assert_eq!(ipl_bootstrap_image.byte_count(), 0x100);
        assert_eq!(ipl_bootstrap_image.bytes(), expected_ipl_bootstrap_bytes);
        assert_eq!(ipl_apploader_handoff_state.stack_pointer_register_value(), 0x815E_DCA8);
        assert_eq!(ipl_apploader_handoff_state.small_data_area2_base_register_value(), 0x814B_5B20);
        assert_eq!(ipl_apploader_handoff_state.small_data_area_base_register_value(), 0x814B_4FC0);
        assert_eq!(
            ipl_apploader_handoff_state.boot_header_block().bytes(),
            &[
                b'G', b'M', b'8', b'E', b'0', b'1', 1, 2, 1, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xC2, 0x33, 0x9F, 0x3D,
            ]
        );
        assert_eq!(ipl_apploader_handoff_state.bi2_block().main_ram_address(), 0x817F_DF80);
        assert_eq!(
            ipl_apploader_handoff_state
                .bi2_block()
                .simulated_memory_size_bytes(),
            0x0180_0000
        );
        assert_eq!(ipl_apploader_handoff_state.bi2_block().bytes()[..0x10], build_sample_bi2_bytes()[..0x10]);
        assert_eq!(
            ipl_apploader_handoff_state.low_memory_words(),
            &[
                crate::GameCubeIplLowMemoryWord::new(0x8000_0020, 0x0D15_EA5E),
                crate::GameCubeIplLowMemoryWord::new(0x8000_0028, 0x0180_0000),
                crate::GameCubeIplLowMemoryWord::new(0x8000_002C, 0x1000_0006),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00CC, 1),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00D0, 0x0100_0000),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00F0, 0x0180_0000),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00F4, 0x817F_DF80),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00F8, 0x09A7_EC80),
                crate::GameCubeIplLowMemoryWord::new(0x8000_00FC, 0x1CF7_C580),
                crate::GameCubeIplLowMemoryWord::new(0x8000_0300, 0x4C00_0064),
                crate::GameCubeIplLowMemoryWord::new(0x8000_0800, 0x4C00_0064),
                crate::GameCubeIplLowMemoryWord::new(0x8000_0C00, 0x4C00_0064),
            ]
        );
        assert_eq!(load_report.main_dol_image().entry_point_address(), 0x8000_3100);
    }

    #[test]
    fn rejects_ipl_dumps_without_any_bs2_body_bytes() {
        let disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GM8E01", "Mario Kart");
        let ipl_bytes = [0xFE; 0x100];
        let load_error = GameCubeProgramLoader::build_load_report(
            GameCubeProgramLoadRequest::new(VirtualPath::new("games/mariokart.gcm"), &disc_bytes)
                .with_ipl_bytes(VirtualPath::new("firmware/gc-ipl.bin"), &ipl_bytes),
        )
        .unwrap_err();

        assert_eq!(
            load_error.message(),
            "gamecube ipl bootstrap image requires more than 256 bytes so the BS2 body exists but the IPL dump only provided 256"
        );
    }

    #[test]
    fn rejects_wii_discs() {
        let disc_bytes = build_disc_header_bytes(DiscFormat::WiiOpticalDisc, *b"RMGE01", "Mario Galaxy");
        let load_error =
            GameCubeProgramLoader::build_load_report(GameCubeProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), &disc_bytes)).unwrap_err();

        assert_eq!(
            load_error.message(),
            "gamecube program loader requires a GameCube optical disc but received a Wii optical disc"
        );
    }

    #[test]
    fn rejects_disc_images_without_enough_boot_metadata_bytes() {
        let disc_bytes = build_raw_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
        let load_error =
            GameCubeProgramLoader::build_load_report(GameCubeProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes)).unwrap_err();

        assert_eq!(
            load_error.message(),
            "gamecube disc boot metadata requires at least 9308 bytes but disc only contains 96"
        );
    }

    #[test]
    fn rejects_main_dol_regions_that_overlap_the_fst_window() {
        let mut disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
        let main_dol_bytes = build_sample_main_dol_bytes();
        write_big_endian_u32(&mut disc_bytes, 0x420, 0x3F80);
        disc_bytes[0x3F80..0x3F80 + main_dol_bytes.len()].copy_from_slice(&main_dol_bytes);

        let load_error =
            GameCubeProgramLoader::build_load_report(GameCubeProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes)).unwrap_err();

        assert_eq!(
            load_error.message(),
            "gamecube program loader fst region 0x4000..0x4500 overlaps main dol region 0x3F80..0x40CE"
        );
    }

    #[test]
    fn rejects_apploader_entry_points_outside_the_staged_bootstrap_image() {
        let mut disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
        write_big_endian_u32(&mut disc_bytes, 0x2450, 0x8120_1880);

        let load_error =
            GameCubeProgramLoader::build_load_report(GameCubeProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes)).unwrap_err();

        assert_eq!(
            load_error.message(),
            "gamecube apploader bootstrap image entry point 0x81201880 falls outside staged apploader image 0x81200000..0x81201880"
        );
    }

    #[test]
    fn rejects_apploader_bootstrap_images_that_overlap_the_retained_apploader_report_surface() {
        let mut disc_bytes = build_raw_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
        let main_dol_bytes = build_sample_main_dol_bytes();
        let main_dol_offset = 0x11_0000usize;
        let fst_offset = 0x12_0000usize;
        write_gamecube_boot_metadata_with_apploader_sizes(&mut disc_bytes, 0x10_0000, 0x20);
        if disc_bytes.len() < fst_offset + 0x500 {
            disc_bytes.resize(fst_offset + 0x500, 0);
        }
        write_big_endian_u32(&mut disc_bytes, 0x420, main_dol_offset as u32);
        write_big_endian_u32(&mut disc_bytes, 0x424, fst_offset as u32);
        disc_bytes[main_dol_offset..main_dol_offset + main_dol_bytes.len()].copy_from_slice(&main_dol_bytes);

        let load_error =
            GameCubeProgramLoader::build_load_report(GameCubeProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes)).unwrap_err();

        assert_eq!(
            load_error.message(),
            "gamecube program loader apploader bootstrap image load range 0x81200000..0x81300020 overlaps retained apploader report surface reservation 0x81300000..0x81300010"
        );
    }

    #[test]
    fn rejects_main_dol_entry_points_outside_loaded_sections() {
        let mut disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
        write_big_endian_u32(&mut disc_bytes, 0x30E0, 0x8000_3148);

        let load_error =
            GameCubeProgramLoader::build_load_report(GameCubeProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes)).unwrap_err();

        assert_eq!(
            load_error.message(),
            "gc/wii executable DOL image entry point 0x80003148 falls outside loaded section ranges 0x80003100..0x80003148, 0x80003200..0x80003206"
        );
    }

    #[test]
    fn rejects_main_dol_bss_ranges_that_extend_past_mem1() {
        let mut disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
        write_big_endian_u32(&mut disc_bytes, 0x30D8, 0x817F_FFF0);

        let load_error =
            GameCubeProgramLoader::build_load_report(GameCubeProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes)).unwrap_err();

        assert_eq!(
            load_error.message(),
            "gc/wii executable DOL image bss load range 0x817FFFF0..0x81800010 falls outside MEM1 0x80000000..0x81800000"
        );
    }

    #[test]
    fn rejects_ipl_backed_main_dol_sections_that_overlap_retained_boot_header_state() {
        let mut disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GM8E01", "Mario Kart");
        write_big_endian_u32(&mut disc_bytes, 0x3048, 0x8000_0000);
        write_big_endian_u32(&mut disc_bytes, 0x30E0, 0x8000_0000);
        let expected_ipl_bootstrap_bytes = (0..0x100)
            .map(|byte_index| byte_index as u8)
            .collect::<Vec<u8>>();
        let ipl_bytes = build_raw_ipl_dump_bytes(&expected_ipl_bootstrap_bytes);

        let load_error = GameCubeProgramLoader::build_load_report(
            GameCubeProgramLoadRequest::new(VirtualPath::new("games/mariokart.gcm"), &disc_bytes)
                .with_ipl_bytes(VirtualPath::new("firmware/gc-ipl.bin"), &ipl_bytes),
        )
        .unwrap_err();

        assert_eq!(
            load_error.message(),
            "gamecube program loader typed main DOL section 0 load range 0x80000000..0x80000048 overlaps retained IPL boot header reservation 0x80000000..0x80000020"
        );
    }

    #[test]
    fn rejects_main_dol_sections_that_overlap_the_retained_apploader_report_surface() {
        let mut disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
        write_big_endian_u32(&mut disc_bytes, 0x3048, 0x8130_0000);
        write_big_endian_u32(&mut disc_bytes, 0x30E0, 0x8130_0000);

        let load_error =
            GameCubeProgramLoader::build_load_report(GameCubeProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes)).unwrap_err();

        assert_eq!(
            load_error.message(),
            "gamecube program loader typed main DOL section 0 load range 0x81300000..0x81300048 overlaps retained apploader report surface reservation 0x81300000..0x81300010"
        );
    }

    fn build_disc_header_bytes(
        format: DiscFormat,
        disc_id_bytes: [u8; 6],
        game_title_text: &str,
    ) -> Vec<u8> {
        let mut disc_bytes = build_raw_disc_header_bytes(format, disc_id_bytes, game_title_text);
        if format == DiscFormat::GameCubeOpticalDisc {
            write_gamecube_boot_metadata(&mut disc_bytes);
        }
        disc_bytes
    }

    fn build_raw_disc_header_bytes(
        format: DiscFormat,
        disc_id_bytes: [u8; 6],
        game_title_text: &str,
    ) -> Vec<u8> {
        let mut disc_bytes = vec![0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
        disc_bytes[..disc_id_bytes.len()].copy_from_slice(&disc_id_bytes);
        disc_bytes[0x06] = 1;
        disc_bytes[0x07] = 2;
        disc_bytes[0x08] = 1;
        disc_bytes[0x09] = 4;
        match format {
            DiscFormat::GameCubeOpticalDisc => {
                disc_bytes[0x1C..0x20].copy_from_slice(&0xC233_9F3Du32.to_be_bytes());
            }
            DiscFormat::WiiOpticalDisc => {
                disc_bytes[0x18..0x1C].copy_from_slice(&0x5D1C_9EA3u32.to_be_bytes());
            }
        }

        let game_title_bytes = game_title_text.as_bytes();
        disc_bytes[0x20..0x20 + game_title_bytes.len()].copy_from_slice(game_title_bytes);
        disc_bytes
    }

    fn write_gamecube_boot_metadata(disc_bytes: &mut Vec<u8>) {
        write_gamecube_boot_metadata_with_apploader_sizes(disc_bytes, 0x1800, 0x80);
    }

    fn write_gamecube_boot_metadata_with_apploader_sizes(
        disc_bytes: &mut Vec<u8>,
        apploader_code_size_bytes: u32,
        apploader_trailer_size_bytes: u32,
    ) {
        let main_dol_bytes = build_sample_main_dol_bytes();
        let apploader_total_byte_count = 0x20usize + apploader_code_size_bytes as usize + apploader_trailer_size_bytes as usize;
        let required_disc_byte_count = (0x2440 + apploader_total_byte_count)
            .max(0x4000 + 0x500)
            .max(0x3000 + main_dol_bytes.len());
        if disc_bytes.len() < required_disc_byte_count {
            disc_bytes.resize(required_disc_byte_count, 0);
        }

        disc_bytes[0x440..0x2440].copy_from_slice(&build_sample_bi2_bytes());
        write_big_endian_u32(disc_bytes, 0x420, 0x3000);
        write_big_endian_u32(disc_bytes, 0x424, 0x4000);
        write_big_endian_u32(disc_bytes, 0x428, 0x500);
        write_big_endian_u32(disc_bytes, 0x42C, 0x900);
        disc_bytes[0x2440..0x2450].copy_from_slice(&[
            b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
        ]);
        write_big_endian_u32(disc_bytes, 0x2450, 0x8120_0000);
        write_big_endian_u32(disc_bytes, 0x2454, apploader_code_size_bytes);
        write_big_endian_u32(disc_bytes, 0x2458, apploader_trailer_size_bytes);
        write_synthetic_apploader_body_bytes(disc_bytes, 0x2460, apploader_code_size_bytes as usize, apploader_trailer_size_bytes as usize);
        disc_bytes[0x3000..0x3000 + main_dol_bytes.len()].copy_from_slice(&main_dol_bytes);
    }

    fn build_sample_bi2_bytes() -> [u8; 0x2000] {
        let mut bi2_bytes = [0u8; 0x2000];
        for bi2_byte_index in 0..bi2_bytes.len() {
            bi2_bytes[bi2_byte_index] = (bi2_byte_index % u8::MAX as usize) as u8;
        }
        write_big_endian_u32(&mut bi2_bytes, 0x00, 0x20);
        write_big_endian_u32(&mut bi2_bytes, 0x04, 0x0180_0000);
        write_big_endian_u32(&mut bi2_bytes, 0x08, 0x100);
        write_big_endian_u32(&mut bi2_bytes, 0x0C, 1);
        write_big_endian_u32(&mut bi2_bytes, 0x18, 1);
        bi2_bytes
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
        write_instruction_word(&mut text_section_bytes, 0x00, 0x7D88_02A6);
        write_instruction_word(&mut text_section_bytes, 0x04, 0x3C20_816F);
        write_instruction_word(&mut text_section_bytes, 0x08, 0x6021_FFF0);
        write_instruction_word(&mut text_section_bytes, 0x0C, 0x3861_0010);
        write_instruction_word(&mut text_section_bytes, 0x10, 0x6464_0001);
        write_instruction_word(&mut text_section_bytes, 0x14, 0x6084_2345);
        write_instruction_word(&mut text_section_bytes, 0x18, 0x3CC0_8000);
        write_instruction_word(&mut text_section_bytes, 0x1C, 0x60C6_31FC);
        write_instruction_word(&mut text_section_bytes, 0x20, 0x9486_0004);
        write_instruction_word(&mut text_section_bytes, 0x24, 0x3906_FFFC);
        write_instruction_word(&mut text_section_bytes, 0x28, 0x84E8_0004);
        write_instruction_word(&mut text_section_bytes, 0x2C, 0x7CCB_3378);
        write_instruction_word(&mut text_section_bytes, 0x30, 0x8D2B_0004);
        write_instruction_word(&mut text_section_bytes, 0x34, 0x9D2B_0001);
        write_instruction_word(&mut text_section_bytes, 0x38, 0xA546_0004);
        write_instruction_word(&mut text_section_bytes, 0x3C, 0xB543_0002);
        write_instruction_word(&mut text_section_bytes, 0x40, 0x7D88_03A6);
        write_instruction_word(&mut text_section_bytes, 0x44, 0x4E80_0020);
        text_section_bytes
    }

    fn build_raw_ipl_dump_bytes(expected_bootstrap_bytes: &[u8]) -> Vec<u8> {
        let mut raw_ipl_dump_bytes = vec![0xAA; 0x100];
        let mut encrypted_bootstrap_bytes = expected_bootstrap_bytes.to_vec();
        descramble_ipl_bootstrap_bytes(&mut encrypted_bootstrap_bytes);
        raw_ipl_dump_bytes.extend_from_slice(&encrypted_bootstrap_bytes);
        raw_ipl_dump_bytes
    }

    fn descramble_ipl_bootstrap_bytes(bytes: &mut [u8]) {
        let mut accumulator = 0u8;
        let mut accumulated_bit_count = 0u8;
        let mut t_state = 0x2953u16;
        let mut u_state = 0xD9C2u16;
        let mut v_state = 0x3FF1u16;
        let mut x_state = 1u8;

        for bootstrap_byte in bytes.iter_mut() {
            for _ in 0..8 {
                let t_low_bit = (t_state & 1) as u8;
                let t_next_bit = ((t_state >> 1) & 1) as u8;
                let u_low_bit = (u_state & 1) as u8;
                let u_next_bit = ((u_state >> 1) & 1) as u8;
                let v_low_bit = (v_state & 1) as u8;

                x_state ^= t_next_bit ^ v_low_bit;
                x_state ^= u_low_bit | u_next_bit;
                x_state ^= ((t_low_bit ^ u_next_bit ^ v_low_bit) & (t_low_bit ^ u_low_bit)) & 1;

                if t_low_bit == u_low_bit {
                    v_state >>= 1;
                    if v_low_bit != 0 {
                        v_state ^= 0xB3D0;
                    }
                }

                if t_low_bit == 0 {
                    u_state >>= 1;
                    if u_low_bit != 0 {
                        u_state ^= 0xFB10;
                    }
                }

                t_state >>= 1;
                if t_low_bit != 0 {
                    t_state ^= 0xA740;
                }

                accumulated_bit_count += 1;
                accumulator = (accumulator << 1) | x_state;
            }

            if accumulated_bit_count == 8 {
                *bootstrap_byte ^= accumulator;
                accumulated_bit_count = 0;
            }
        }
    }

    fn write_big_endian_u32(
        destination_bytes: &mut [u8],
        offset: usize,
        value: u32,
    ) {
        destination_bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }

    fn write_instruction_word(
        destination_bytes: &mut [u8],
        offset: usize,
        instruction_word: u32,
    ) {
        write_big_endian_u32(destination_bytes, offset, instruction_word);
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
        ]
        .into_iter()
        {
            write_big_endian_u32(disc_bytes, apploader_code_offset + instruction_offset, instruction_word);
        }

        let apploader_trailer_offset = apploader_code_offset + apploader_code_size_bytes;
        for apploader_trailer_byte_index in 0..apploader_trailer_size_bytes {
            disc_bytes[apploader_trailer_offset + apploader_trailer_byte_index] = 0xC0 | ((apploader_trailer_byte_index % 0x20) as u8);
        }
    }
}
