use common_errors::DolrusError;
use emulation_common_disc::{DiscFormat, WiiPartitionHeader, WiiPartitionKind, WiiPartitionTable};
use emulation_common_loader::{
    GcWiiExecutableDolImage, GcWiiFileSystemTableImage, GcWiiOpticalDiscLoader, GcWiiReservedMem1Region, validate_gc_wii_boot_region_layout,
    validate_gc_wii_main_dol_mem1_reservations, validate_gc_wii_staged_mem1_reservations,
};
use emulation_powerpc_broadway::BroadwayModel;

use crate::{
    WiiApploaderBootstrapImage, WiiBootPath, WiiDataPartitionLoadMetadata, WiiDiscIdentity, WiiPartitionTicket, WiiProgramLoadReport, WiiProgramLoadRequest,
    build_wii_bootstrap_mem1_reservations, wii_encrypted_partition_data_reader::WiiEncryptedPartitionDataReader,
};

#[derive(Debug, Default)]
pub struct WiiProgramLoader;

impl WiiProgramLoader {
    /// Validates Wii optical-disc media and captures boot metadata for future machine bring-up.
    pub fn build_load_report(load_request: WiiProgramLoadRequest<'_>) -> Result<WiiProgramLoadReport, DolrusError> {
        let disc_load_report = GcWiiOpticalDiscLoader::build_load_report(load_request.to_optical_disc_load_request())?;
        if disc_load_report.disc_layout().format != DiscFormat::WiiOpticalDisc {
            return Err(DolrusError::new(
                "wii program loader requires a Wii optical disc but received a GameCube optical disc",
            ));
        }

        let disc_identity = WiiDiscIdentity::from_disc_header(disc_load_report.disc_header())?;
        let partition_table = WiiPartitionTable::parse(load_request.disc_bytes())?;
        let data_partition_entry = partition_table
            .first_partition_of_kind(WiiPartitionKind::Data)
            .ok_or_else(|| DolrusError::new("wii program loader requires at least one data partition in the partition table"))?;
        let data_partition_ticket = WiiPartitionTicket::parse(load_request.disc_bytes(), data_partition_entry.partition_offset_bytes())?;
        let data_partition_header = WiiPartitionHeader::parse(load_request.disc_bytes(), data_partition_entry.partition_offset_bytes())?;
        let data_partition_metadata =
            WiiDataPartitionLoadMetadata::from_partition_table_entry_and_header(data_partition_entry, data_partition_ticket, data_partition_header);
        let data_partition_image = match load_request.partition_decryption_keys() {
            Some(partition_decryption_keys) => Some(WiiEncryptedPartitionDataReader::read_data_partition_image(
                load_request.disc_bytes(),
                data_partition_metadata,
                partition_decryption_keys,
            )?),
            None => None,
        };
        let decrypted_partition_boot_metadata = match load_request.partition_decryption_keys() {
            Some(partition_decryption_keys) => Some(WiiEncryptedPartitionDataReader::read_boot_metadata(
                load_request.disc_bytes(),
                data_partition_metadata,
                partition_decryption_keys,
            )?),
            None => None,
        };
        let apploader_image = match (load_request.partition_decryption_keys(), decrypted_partition_boot_metadata) {
            (Some(partition_decryption_keys), Some(boot_metadata)) => Some(WiiEncryptedPartitionDataReader::read_apploader_image(
                load_request.disc_bytes(),
                data_partition_metadata,
                partition_decryption_keys,
                boot_metadata.apploader(),
            )?),
            _ => None,
        };
        let apploader_bootstrap_image = match apploader_image.as_ref() {
            Some(apploader_image) => Some(WiiApploaderBootstrapImage::from_disc_image(apploader_image)?),
            None => None,
        };
        let main_dol_image = match (data_partition_image.as_ref(), decrypted_partition_boot_metadata) {
            (Some(partition_data_image), Some(boot_metadata)) => Some(read_main_dol_image(partition_data_image, boot_metadata.main_dol_offset_bytes())?),
            _ => None,
        };
        let fst_image = match (data_partition_image.as_ref(), decrypted_partition_boot_metadata) {
            (Some(partition_data_image), Some(boot_metadata)) => Some(read_fst_image(
                partition_data_image,
                boot_metadata.fst_offset_bytes(),
                boot_metadata.fst_size_bytes(),
            )?),
            _ => None,
        };
        if let Some(boot_metadata) = decrypted_partition_boot_metadata {
            let reserved_regions = build_wii_bootstrap_mem1_reservations(Some(boot_metadata.fst_maximum_size_bytes()))?;
            if let Some(apploader_bootstrap_image) = apploader_bootstrap_image.as_ref() {
                validate_wii_apploader_bootstrap_mem1_reservations(apploader_bootstrap_image, &reserved_regions)?;
            }
            if let Some(main_dol_image) = main_dol_image.as_ref() {
                validate_gc_wii_boot_region_layout(
                    "wii program loader",
                    boot_metadata.main_dol_offset_bytes(),
                    Some(main_dol_image.byte_count() as u64),
                    boot_metadata.fst_offset_bytes(),
                    boot_metadata.fst_size_bytes(),
                    boot_metadata.fst_maximum_size_bytes(),
                    boot_metadata.apploader_offset_bytes(),
                    boot_metadata.apploader_total_byte_count(),
                )?;
                validate_gc_wii_main_dol_mem1_reservations("wii program loader", main_dol_image, &reserved_regions)?;
            }
        }

        Ok(WiiProgramLoadReport::new(
            WiiBootPath::OpticalDisc,
            disc_load_report,
            disc_identity,
            data_partition_metadata,
            data_partition_image,
            decrypted_partition_boot_metadata,
            fst_image,
            apploader_image,
            apploader_bootstrap_image,
            main_dol_image,
            BroadwayModel::new(),
        ))
    }
}

fn read_main_dol_image(
    partition_data_image: &crate::WiiPartitionDataImage,
    main_dol_offset_bytes: u64,
) -> Result<GcWiiExecutableDolImage, DolrusError> {
    let remaining_partition_byte_count = (partition_data_image.byte_count() as u64)
        .checked_sub(main_dol_offset_bytes)
        .ok_or_else(|| {
            DolrusError::new(format!(
                "wii program loader main DOL offset {main_dol_offset_bytes} exceeds the decrypted partition size {}",
                partition_data_image.byte_count()
            ))
        })?;
    let main_dol_source_bytes = partition_data_image.read_bytes(main_dol_offset_bytes, remaining_partition_byte_count)?;

    GcWiiExecutableDolImage::parse(main_dol_source_bytes)
}

fn read_fst_image(
    partition_data_image: &crate::WiiPartitionDataImage,
    fst_offset_bytes: u64,
    fst_size_bytes: u32,
) -> Result<GcWiiFileSystemTableImage, DolrusError> {
    let fst_source_bytes = partition_data_image.read_bytes(fst_offset_bytes, u64::from(fst_size_bytes))?;

    Ok(GcWiiFileSystemTableImage::new(fst_source_bytes.to_vec()))
}

fn validate_wii_apploader_bootstrap_mem1_reservations(
    apploader_bootstrap_image: &WiiApploaderBootstrapImage,
    reserved_regions: &[GcWiiReservedMem1Region],
) -> Result<(), DolrusError> {
    let bootstrap_byte_count = u32::try_from(apploader_bootstrap_image.byte_count()).map_err(|_| {
        DolrusError::new(format!(
            "wii program loader could not represent staged apploader bootstrap size {} as u32",
            apploader_bootstrap_image.byte_count()
        ))
    })?;
    validate_gc_wii_staged_mem1_reservations(
        "wii program loader",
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
    use emulation_common_disc::DiscFormat;
    use emulation_powerpc_core::PowerPcPrivilegeLevel;

    use super::WiiProgramLoader;
    use crate::wii_synthetic_disc_fixture::{
        WiiEncryptedPartitionBootMetadataFixture, build_disc_header_bytes, build_sample_fst_bytes, build_sample_main_dol_bytes,
        build_sample_text_section_bytes, build_wii_disc_bytes,
    };
    use crate::{WiiBootPath, WiiPartitionDecryptionKeys, WiiProgramLoadRequest};

    #[test]
    fn builds_wii_optical_disc_load_reports() {
        let disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x50000, 0), (0x60000, 1)], None);
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_digest(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0xAB, 0xCD]));

        let load_report = WiiProgramLoader::build_load_report(load_request).unwrap();

        assert_eq!(load_report.boot_path(), WiiBootPath::OpticalDisc);
        assert_eq!(
            load_report
                .disc_load_report()
                .boot_image()
                .source_path()
                .as_str(),
            "games/galaxy.iso"
        );
        assert_eq!(load_report.disc_load_report().disc_layout().format, DiscFormat::WiiOpticalDisc);
        assert_eq!(
            load_report.disc_load_report().disc_layout().digest,
            Some(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0xAB, 0xCD]))
        );
        assert_eq!(load_report.disc_identity().game_code(), "RMG");
        assert_eq!(load_report.disc_identity().region_code(), 'E');
        assert_eq!(load_report.disc_identity().maker_code(), "01");
        assert_eq!(load_report.data_partition_metadata().partition_group_index(), 0);
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_index_within_group(),
            0
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_table_entry_offset_bytes(),
            0x40020
        );
        assert_eq!(load_report.data_partition_metadata().partition_offset_bytes(), 0x50000);
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_ticket()
                .encrypted_title_key_bytes(),
            [
                0x10, 0x32, 0x54, 0x76, 0x98, 0xBA, 0xDC, 0xFE, 0x55, 0x44, 0x33, 0x22, 0x11, 0xAA, 0xBB, 0xCC
            ]
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_ticket()
                .title_id(),
            0x0001_0000_524D_4745
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_ticket()
                .common_key_index(),
            1
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_ticket()
                .title_key_initialization_vector_bytes(),
            [
                0x00, 0x01, 0x00, 0x00, 0x52, 0x4D, 0x47, 0x45, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_header()
                .tmd_size_bytes(),
            0x100
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_header()
                .tmd_offset_bytes(),
            0x2C0
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_header()
                .cert_chain_size_bytes(),
            0x80
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_header()
                .cert_chain_offset_bytes(),
            0x400
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_header()
                .h3_table_offset_bytes(),
            0x1000
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_header()
                .data_offset_bytes(),
            0x20000
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_header()
                .data_size_bytes(),
            0x40000
        );
        assert!(load_report.decrypted_partition_boot_metadata().is_none());
        assert!(load_report.data_partition_image().is_none());
        assert!(load_report.fst_image().is_none());
        assert!(load_report.apploader_bootstrap_image().is_none());
        assert!(load_report.main_dol_image().is_none());
        assert_eq!(
            load_report
                .data_partition_metadata()
                .tmd_absolute_offset_bytes(),
            0x502C0
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .cert_chain_absolute_offset_bytes(),
            0x50400
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .h3_table_absolute_offset_bytes(),
            0x51000
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_data_absolute_offset_bytes(),
            0x70000
        );
        assert!(load_report.cpu_model().supports_paired_single);
        assert_eq!(
            load_report
                .cpu_model()
                .default_machine_state_register
                .privilege_level,
            PowerPcPrivilegeLevel::Supervisor
        );
    }

    #[test]
    fn builds_wii_load_reports_with_decrypted_partition_boot_metadata_when_common_keys_are_available() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(WiiEncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
        );
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes));

        let load_report = WiiProgramLoader::build_load_report(load_request).unwrap();
        let boot_metadata = load_report.decrypted_partition_boot_metadata().unwrap();
        let data_partition_image = load_report.data_partition_image().unwrap();
        let fst_image = load_report.fst_image().unwrap();
        let main_dol_image = load_report.main_dol_image().unwrap();
        let expected_fst_bytes = build_sample_fst_bytes(0x500);

        assert_eq!(boot_metadata.main_dol_offset_bytes(), 0x3000);
        assert_eq!(boot_metadata.main_dol_absolute_offset_bytes(), 0x73000);
        assert_eq!(boot_metadata.fst_offset_bytes(), 0x4000);
        assert_eq!(boot_metadata.fst_absolute_offset_bytes(), 0x74000);
        assert_eq!(boot_metadata.fst_size_bytes(), 0x500);
        assert_eq!(boot_metadata.fst_maximum_size_bytes(), 0x900);
        assert_eq!(boot_metadata.apploader_offset_bytes(), 0x2440);
        assert_eq!(boot_metadata.apploader_absolute_offset_bytes(), 0x72440);
        assert_eq!(
            boot_metadata.apploader_build_date_bytes(),
            [
                b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
            ]
        );
        assert_eq!(boot_metadata.apploader_build_date_text(), "2006/08/10");
        assert_eq!(boot_metadata.apploader_entry_point_address(), 0x8120_0000);
        assert_eq!(boot_metadata.apploader_code_size_bytes(), 0x1800);
        assert_eq!(boot_metadata.apploader_trailer_size_bytes(), 0x80);
        assert_eq!(boot_metadata.apploader_total_byte_count(), 0x18A0);
        assert_eq!(fst_image.byte_count(), 0x500);
        assert_eq!(fst_image.bytes(), &expected_fst_bytes);
        assert_eq!(fst_image.read_bytes(0x40, 0x10).unwrap(), &expected_fst_bytes[0x40..0x50]);
        let apploader_image = load_report.apploader_image().unwrap();
        assert_eq!(apploader_image.load_metadata(), boot_metadata.apploader());
        assert_eq!(apploader_image.byte_count(), 0x18A0);
        assert_eq!(
            &apploader_image.bytes()[..0x20],
            &[
                b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0, 0x81, 0x20, 0x00, 0x00, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00, 0x00,
                0x80, 0, 0, 0, 0,
            ]
        );
        let apploader_bootstrap_image = load_report.apploader_bootstrap_image().unwrap();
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
        assert_eq!(main_dol_image.entry_point_address(), 0x8000_3100);
        assert_eq!(main_dol_image.bss_start_address(), 0x8000_3300);
        assert_eq!(main_dol_image.bss_byte_count(), 0x20);
        assert_eq!(main_dol_image.byte_count(), 0x14E);
        assert_eq!(main_dol_image.sections().len(), 2);
        assert_eq!(main_dol_image.sections()[0].load_address(), 0x8000_3100);
        assert_eq!(main_dol_image.sections()[0].bytes(), &build_sample_text_section_bytes());
        assert_eq!(main_dol_image.sections()[1].load_address(), 0x8000_3200);
        assert_eq!(main_dol_image.sections()[1].bytes(), &[0x20, 0x21, 0x22, 0x23, 0x24, 0x25]);
        assert_eq!(data_partition_image.byte_count(), 0x40000);
        assert_eq!(data_partition_image.read_bytes(0x2440, 0x20).unwrap(), &apploader_image.bytes()[..0x20]);
        assert_eq!(
            data_partition_image
                .read_bytes(0x3000, main_dol_image.byte_count() as u64)
                .unwrap(),
            &build_sample_main_dol_bytes(0x8000_3100, 0x8000_3100, 0x8000_3300)[..]
        );
        assert_eq!(
            data_partition_image
                .read_bytes(boot_metadata.fst_offset_bytes(), u64::from(boot_metadata.fst_size_bytes()))
                .unwrap(),
            fst_image.bytes()
        );
    }

    #[test]
    fn rejects_wii_load_reports_when_partition_decryption_keys_are_missing_the_needed_common_key() {
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(WiiEncryptedPartitionBootMetadataFixture::new([0x42; 16], [0x24; 16], 0x0001_0000_524D_4745, 1)),
        );
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(0, [0x55; 16]));

        let load_error = WiiProgramLoader::build_load_report(load_request).unwrap_err();

        assert_eq!(load_error.message(), "wii encrypted partition data reader requires a common key for index 1");
    }

    #[test]
    fn rejects_gamecube_discs() {
        let disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
        let load_error = WiiProgramLoader::build_load_report(WiiProgramLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes)).unwrap_err();

        assert_eq!(
            load_error.message(),
            "wii program loader requires a Wii optical disc but received a GameCube optical disc"
        );
    }

    #[test]
    fn rejects_wii_discs_without_a_data_partition() {
        let disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x60000, 1)], None);
        let load_error =
            WiiProgramLoader::build_load_report(WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())).unwrap_err();

        assert_eq!(
            load_error.message(),
            "wii program loader requires at least one data partition in the partition table"
        );
    }

    #[test]
    fn rejects_wii_discs_with_truncated_data_partition_headers() {
        let mut disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x50000, 0)], None);
        disc_bytes.truncate(0x50000 + 0x2BF);

        let load_error =
            WiiProgramLoader::build_load_report(WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())).unwrap_err();

        assert_eq!(load_error.message(), "wii partition header requires at least 328384 bytes but received 328383");
    }

    #[test]
    fn rejects_wii_discs_with_truncated_data_partition_tickets() {
        let mut disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x50000, 0)], None);
        disc_bytes.truncate(0x50000 + 0x2A3);

        let load_error =
            WiiProgramLoader::build_load_report(WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())).unwrap_err();

        assert_eq!(load_error.message(), "wii partition ticket requires at least 328356 bytes but received 328355");
    }

    #[test]
    fn rejects_main_dol_sections_that_overlap_wii_low_memory_bootstrap_state() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(
                WiiEncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, 0x0001_0000_524D_4745, 1)
                    .with_main_dol_text_load_address(0x8000_0020)
                    .with_main_dol_entry_point_address(0x8000_0020),
            ),
        );
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes));

        let load_error = WiiProgramLoader::build_load_report(load_request).unwrap_err();

        assert_eq!(
            load_error.message(),
            "wii program loader typed main DOL section 0 load range 0x80000020..0x80000068 overlaps wii low-memory bootstrap words reservation 0x80000020..0x80000040"
        );
    }

    #[test]
    fn rejects_main_dol_sections_that_overlap_the_wii_fst_reservation() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(
                WiiEncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, 0x0001_0000_524D_4745, 1)
                    .with_main_dol_text_load_address(0x817F_F700)
                    .with_main_dol_entry_point_address(0x817F_F700),
            ),
        );
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes));

        let load_error = WiiProgramLoader::build_load_report(load_request).unwrap_err();

        assert_eq!(
            load_error.message(),
            "wii program loader typed main DOL section 0 load range 0x817FF700..0x817FF748 overlaps wii bootstrap FST reservation reservation 0x817FF700..0x81800000"
        );
    }

    #[test]
    fn rejects_main_dol_sections_that_overlap_the_wii_apploader_callback_table() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(
                WiiEncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)
                    .with_main_dol_text_load_address(0x8000_4000)
                    .with_main_dol_entry_point_address(0x8000_4000),
            ),
        );

        let load_error = WiiProgramLoader::build_load_report(
            WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
                .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
        )
        .unwrap_err();

        assert_eq!(
            load_error.message(),
            "wii program loader typed main DOL section 0 load range 0x80004000..0x80004048 overlaps wii apploader callback table reservation 0x80004000..0x8000400C"
        );
    }

    #[test]
    fn rejects_main_dol_sections_that_overlap_the_wii_apploader_report_surface() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(
                WiiEncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)
                    .with_main_dol_text_load_address(0x8130_0000)
                    .with_main_dol_entry_point_address(0x8130_0000),
            ),
        );

        let load_error = WiiProgramLoader::build_load_report(
            WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
                .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes)),
        )
        .unwrap_err();

        assert_eq!(
            load_error.message(),
            "wii program loader typed main DOL section 0 load range 0x81300000..0x81300048 overlaps wii apploader report surface reservation 0x81300000..0x81300010"
        );
    }

    #[test]
    fn rejects_main_dol_regions_that_overlap_the_fst_window() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(WiiEncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1).with_main_dol_offset(0x3F80)),
        );
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes));

        let load_error = WiiProgramLoader::build_load_report(load_request).unwrap_err();

        assert_eq!(
            load_error.message(),
            "wii program loader fst region 0x4000..0x4500 overlaps main dol region 0x3F80..0x40CE"
        );
    }

    #[test]
    fn rejects_apploader_entry_points_outside_the_staged_bootstrap_image() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(WiiEncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1).with_apploader_entry_point_address(0x8120_1880)),
        );
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes));

        let load_error = WiiProgramLoader::build_load_report(load_request).unwrap_err();

        assert_eq!(
            load_error.message(),
            "wii apploader bootstrap image entry point 0x81201880 falls outside staged apploader image 0x81200000..0x81201880"
        );
    }

    #[test]
    fn rejects_apploader_bootstrap_images_that_overlap_the_wii_apploader_report_surface() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(
                WiiEncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)
                    .with_main_dol_offset(0x11_0000)
                    .with_fst_offset_bytes(0x12_0000)
                    .with_apploader_size_bytes(0x10_0000, 0x20),
            ),
        );
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes));

        let load_error = WiiProgramLoader::build_load_report(load_request).unwrap_err();

        assert_eq!(
            load_error.message(),
            "wii program loader apploader bootstrap image load range 0x81200000..0x81300020 overlaps wii apploader report surface reservation 0x81300000..0x81300010"
        );
    }

    #[test]
    fn rejects_main_dol_entry_points_outside_loaded_sections() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(WiiEncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1).with_main_dol_entry_point_address(0x8000_3148)),
        );
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes));

        let load_error = WiiProgramLoader::build_load_report(load_request).unwrap_err();

        assert_eq!(
            load_error.message(),
            "gc/wii executable DOL image entry point 0x80003148 falls outside loaded section ranges 0x80003100..0x80003148, 0x80003200..0x80003206"
        );
    }

    #[test]
    fn rejects_main_dol_bss_ranges_that_extend_past_mem1() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let disc_bytes = build_wii_disc_bytes(
            *b"RMGE01",
            "Mario Galaxy",
            &[(0x50000, 0)],
            Some(WiiEncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1).with_main_dol_bss_start_address(0x817F_FFF0)),
        );
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes));

        let load_error = WiiProgramLoader::build_load_report(load_request).unwrap_err();

        assert_eq!(
            load_error.message(),
            "gc/wii executable DOL image bss load range 0x817FFFF0..0x81800010 falls outside MEM1 0x80000000..0x81800000"
        );
    }
}
