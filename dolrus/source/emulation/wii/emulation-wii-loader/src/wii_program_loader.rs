use common_errors::DolrusError;
use emulation_common_disc::{DiscFormat, WiiPartitionHeader, WiiPartitionKind, WiiPartitionTable};
use emulation_common_loader::{
    GcWiiExecutableDolImage, GcWiiFileSystemTableImage, GcWiiOpticalDiscLoader, GcWiiReservedMem1Region, validate_gc_wii_boot_region_layout,
    validate_gc_wii_main_dol_mem1_reservations, validate_gc_wii_staged_mem1_reservations,
};
use emulation_powerpc_broadway::BroadwayModel;

use crate::{
    WiiApploaderBootstrapImage, WiiBootPath, WiiDataPartitionLoadMetadata, WiiDiscIdentity, WiiPartitionTicket, WiiProgramLoadReport, WiiProgramLoadRequest,
    wii_encrypted_partition_data_reader::WiiEncryptedPartitionDataReader,
};

#[derive(Debug, Default)]
pub struct WiiProgramLoader;

const WII_PROGRAM_LOADER_MEM1_TOP_ADDRESS: u32 = 0x8180_0000;
const WII_PROGRAM_LOADER_FST_ALIGNMENT_BYTES: u32 = 32;
const WII_PROGRAM_LOADER_APPLOADER_CALLBACK_TABLE_START_ADDRESS: u32 = 0x8000_4000;
const WII_PROGRAM_LOADER_APPLOADER_CALLBACK_TABLE_BYTE_COUNT: u32 = 0x0C;
const WII_PROGRAM_LOADER_APPLOADER_REPORT_SURFACE_START_ADDRESS: u32 = 0x8130_0000;
const WII_PROGRAM_LOADER_APPLOADER_REPORT_SURFACE_BYTE_COUNT: u32 = 0x10;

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
            let reserved_regions = build_wii_bootstrap_mem1_reservations(boot_metadata.fst_maximum_size_bytes())?;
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

fn build_wii_bootstrap_mem1_reservations(fst_maximum_size_bytes: u32) -> Result<Vec<GcWiiReservedMem1Region>, DolrusError> {
    let fst_reservation_byte_count = align_up_u32(fst_maximum_size_bytes, WII_PROGRAM_LOADER_FST_ALIGNMENT_BYTES)?;
    let fst_reservation_start_address = WII_PROGRAM_LOADER_MEM1_TOP_ADDRESS
        .checked_sub(fst_reservation_byte_count)
        .ok_or_else(|| {
            DolrusError::new(format!(
                "wii program loader FST reservation of {fst_reservation_byte_count} bytes exceeds MEM1 top address 0x{WII_PROGRAM_LOADER_MEM1_TOP_ADDRESS:08X}"
            ))
        })?;

    Ok(vec![
        GcWiiReservedMem1Region::new("wii low-memory disc id", 0x8000_0000, 6),
        GcWiiReservedMem1Region::new("wii low-memory bootstrap words", 0x8000_0020, 0x20),
        GcWiiReservedMem1Region::new("wii low-memory TV mode word", 0x8000_00CC, 4),
        GcWiiReservedMem1Region::new("wii low-memory thread init word", 0x8000_00E4, 4),
        GcWiiReservedMem1Region::new("wii low-memory MEM1 shadow words", 0x8000_00F0, 0x10),
        GcWiiReservedMem1Region::new("wii low-memory EXI words", 0x8000_30C0, 8),
        GcWiiReservedMem1Region::new("wii low-memory boot scratch words", 0x8000_30D8, 0x0A),
        GcWiiReservedMem1Region::new("wii low-memory console type halfword", 0x8000_30E6, 2),
        GcWiiReservedMem1Region::new("wii low-memory apploader state word", 0x8000_30F0, 4),
        GcWiiReservedMem1Region::new("wii low-memory OS init block", 0x8000_315C, 4),
        GcWiiReservedMem1Region::new("wii low-memory running game id block", 0x8000_3180, 8),
        GcWiiReservedMem1Region::new("wii low-memory partition handoff words", 0x8000_3194, 8),
        GcWiiReservedMem1Region::new(
            "wii apploader callback table",
            WII_PROGRAM_LOADER_APPLOADER_CALLBACK_TABLE_START_ADDRESS,
            WII_PROGRAM_LOADER_APPLOADER_CALLBACK_TABLE_BYTE_COUNT,
        ),
        GcWiiReservedMem1Region::new(
            "wii apploader report surface",
            WII_PROGRAM_LOADER_APPLOADER_REPORT_SURFACE_START_ADDRESS,
            WII_PROGRAM_LOADER_APPLOADER_REPORT_SURFACE_BYTE_COUNT,
        ),
        GcWiiReservedMem1Region::new("wii bootstrap FST reservation", fst_reservation_start_address, fst_reservation_byte_count),
    ])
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

fn align_up_u32(
    value: u32,
    alignment_bytes: u32,
) -> Result<u32, DolrusError> {
    if alignment_bytes == 0 {
        return Err(DolrusError::new("wii program loader cannot align an FST reservation to zero bytes"));
    }

    let alignment_mask = alignment_bytes
        .checked_sub(1)
        .ok_or_else(|| DolrusError::new("wii program loader alignment subtraction underflowed"))?;
    value
        .checked_add(alignment_mask)
        .map(|aligned_value| aligned_value & !alignment_mask)
        .ok_or_else(|| DolrusError::new(format!("wii program loader FST alignment overflowed for {value} bytes")))
}

#[cfg(test)]
mod tests {
    use aes::cipher::{BlockEncrypt, KeyInit};
    use common_crypto::{DigestAlgorithm, DigestDescriptor};
    use common_filesystem::VirtualPath;
    use emulation_common_disc::{DISC_HEADER_REQUIRED_BYTE_COUNT, DiscFormat};
    use emulation_powerpc_core::PowerPcPrivilegeLevel;

    use super::WiiProgramLoader;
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
            Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)),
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
            Some(EncryptedPartitionBootMetadataFixture::new([0x42; 16], [0x24; 16], 0x0001_0000_524D_4745, 1)),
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
                EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, 0x0001_0000_524D_4745, 1)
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
                EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, 0x0001_0000_524D_4745, 1)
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
                EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)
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
                EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)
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
            Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1).with_main_dol_offset(0x3F80)),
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
            Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1).with_apploader_entry_point_address(0x8120_1880)),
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
                EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1)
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
            Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1).with_main_dol_entry_point_address(0x8000_3148)),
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
            Some(EncryptedPartitionBootMetadataFixture::new(common_key_bytes, title_key_bytes, title_id, 1).with_main_dol_bss_start_address(0x817F_FFF0)),
        );
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_partition_decryption_keys(WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes));

        let load_error = WiiProgramLoader::build_load_report(load_request).unwrap_err();

        assert_eq!(
            load_error.message(),
            "gc/wii executable DOL image bss load range 0x817FFFF0..0x81800010 falls outside MEM1 0x80000000..0x81800000"
        );
    }

    fn build_disc_header_bytes(
        format: DiscFormat,
        disc_id_bytes: [u8; 6],
        game_title_text: &str,
    ) -> [u8; DISC_HEADER_REQUIRED_BYTE_COUNT] {
        let mut disc_header_bytes = [0u8; DISC_HEADER_REQUIRED_BYTE_COUNT];
        disc_header_bytes[..disc_id_bytes.len()].copy_from_slice(&disc_id_bytes);
        disc_header_bytes[0x06] = 1;
        disc_header_bytes[0x07] = 2;
        disc_header_bytes[0x08] = 1;
        disc_header_bytes[0x09] = 4;
        match format {
            DiscFormat::GameCubeOpticalDisc => {
                disc_header_bytes[0x1C..0x20].copy_from_slice(&0xC233_9F3Du32.to_be_bytes());
            }
            DiscFormat::WiiOpticalDisc => {
                disc_header_bytes[0x18..0x1C].copy_from_slice(&0x5D1C_9EA3u32.to_be_bytes());
            }
        }

        let game_title_bytes = game_title_text.as_bytes();
        disc_header_bytes[0x20..0x20 + game_title_bytes.len()].copy_from_slice(game_title_bytes);
        disc_header_bytes
    }

    fn build_wii_disc_bytes(
        disc_id_bytes: [u8; 6],
        game_title_text: &str,
        partition_entries: &[(u32, u32)],
        encrypted_partition_boot_metadata_fixture: Option<EncryptedPartitionBootMetadataFixture>,
    ) -> Vec<u8> {
        let partition_table_offset = 0x40020usize;
        let partition_data_size_bytes = encrypted_partition_boot_metadata_fixture
            .map(EncryptedPartitionBootMetadataFixture::required_partition_data_size_bytes)
            .unwrap_or(0x40000);
        let maximum_partition_offset = partition_entries
            .iter()
            .map(|(partition_offset_bytes, _)| *partition_offset_bytes as usize)
            .max()
            .unwrap_or(0);
        let encrypted_partition_cluster_required_byte_count = if let Some(encrypted_partition_boot_metadata_fixture) = encrypted_partition_boot_metadata_fixture
        {
            maximum_partition_offset
                + 0x20000
                + encrypted_partition_boot_metadata_fixture
                    .encrypted_partition_data_bytes(partition_data_size_bytes)
                    .len()
        } else {
            maximum_partition_offset + 0x20001
        };
        let disc_byte_count = encrypted_partition_cluster_required_byte_count.max(partition_table_offset + (partition_entries.len() * 8));
        let mut disc_bytes = vec![0u8; disc_byte_count];

        disc_bytes[..DISC_HEADER_REQUIRED_BYTE_COUNT].copy_from_slice(&build_disc_header_bytes(DiscFormat::WiiOpticalDisc, disc_id_bytes, game_title_text));
        write_big_endian_u32(&mut disc_bytes, 0x40000, partition_entries.len() as u32);
        write_big_endian_u32(&mut disc_bytes, 0x40004, (partition_table_offset as u32) >> 2);

        for (partition_index, (partition_offset_bytes, partition_kind_type_code)) in partition_entries.iter().enumerate() {
            let partition_table_entry_offset = partition_table_offset + (partition_index * 8);
            write_big_endian_u32(&mut disc_bytes, partition_table_entry_offset, partition_offset_bytes >> 2);
            write_big_endian_u32(&mut disc_bytes, partition_table_entry_offset + 4, *partition_kind_type_code);
            write_partition_header_bytes(&mut disc_bytes, *partition_offset_bytes as usize, partition_data_size_bytes as u32);
            if let Some(encrypted_partition_boot_metadata_fixture) = encrypted_partition_boot_metadata_fixture {
                write_encrypted_partition_boot_metadata_cluster(&mut disc_bytes, *partition_offset_bytes as usize, encrypted_partition_boot_metadata_fixture);
            }
        }

        disc_bytes
    }

    fn write_partition_header_bytes(
        disc_bytes: &mut [u8],
        partition_offset: usize,
        partition_data_size_bytes: u32,
    ) {
        write_big_endian_u32(disc_bytes, partition_offset, 0x0001_0001);
        disc_bytes[partition_offset + 0x1BF..partition_offset + 0x1CF].copy_from_slice(&[
            0x10, 0x32, 0x54, 0x76, 0x98, 0xBA, 0xDC, 0xFE, 0x55, 0x44, 0x33, 0x22, 0x11, 0xAA, 0xBB, 0xCC,
        ]);
        write_big_endian_u64(disc_bytes, partition_offset + 0x1DC, 0x0001_0000_524D_4745);
        disc_bytes[partition_offset + 0x1F1] = 1;
        write_big_endian_u32(disc_bytes, partition_offset + 0x2A4, 0x100);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2A8, 0x2C0 >> 2);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2AC, 0x80);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2B0, 0x400 >> 2);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2B4, 0x1000 >> 2);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2B8, 0x20000 >> 2);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2BC, partition_data_size_bytes >> 2);
    }

    fn write_encrypted_partition_boot_metadata_cluster(
        disc_bytes: &mut [u8],
        partition_offset: usize,
        encrypted_partition_boot_metadata_fixture: EncryptedPartitionBootMetadataFixture,
    ) {
        disc_bytes[partition_offset + 0x1BF..partition_offset + 0x1CF].copy_from_slice(&encrypted_partition_boot_metadata_fixture.encrypted_title_key_bytes());
        write_big_endian_u64(disc_bytes, partition_offset + 0x1DC, encrypted_partition_boot_metadata_fixture.title_id());
        disc_bytes[partition_offset + 0x1F1] = encrypted_partition_boot_metadata_fixture.common_key_index();

        let data_cluster_offset = partition_offset + 0x20000;
        let encrypted_partition_data_bytes = encrypted_partition_boot_metadata_fixture
            .encrypted_partition_data_bytes(encrypted_partition_boot_metadata_fixture.required_partition_data_size_bytes());
        disc_bytes[data_cluster_offset..data_cluster_offset + encrypted_partition_data_bytes.len()].copy_from_slice(&encrypted_partition_data_bytes);
    }

    #[derive(Clone, Copy)]
    struct EncryptedPartitionBootMetadataFixture {
        encrypted_title_key_bytes: [u8; 16],
        title_id: u64,
        common_key_index: u8,
        cluster_user_data_iv_bytes: [u8; 16],
        title_key_bytes: [u8; 16],
        main_dol_offset_bytes: u32,
        fst_offset_bytes: u32,
        main_dol_text_load_address: u32,
        main_dol_entry_point_address: u32,
        main_dol_bss_start_address: u32,
        apploader_entry_point_address: u32,
        apploader_code_size_bytes: u32,
        apploader_trailer_size_bytes: u32,
    }

    impl EncryptedPartitionBootMetadataFixture {
        fn new(
            common_key_bytes: [u8; 16],
            title_key_bytes: [u8; 16],
            title_id: u64,
            common_key_index: u8,
        ) -> Self {
            let cluster_user_data_iv_bytes = [
                0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x8B, 0x8C, 0x8D, 0x8E, 0x8F,
            ];
            let encrypted_title_key_bytes = encrypt_title_key_bytes(common_key_bytes, title_id, title_key_bytes);

            Self {
                encrypted_title_key_bytes,
                title_id,
                common_key_index,
                cluster_user_data_iv_bytes,
                title_key_bytes,
                main_dol_offset_bytes: 0x3000,
                fst_offset_bytes: 0x4000,
                main_dol_text_load_address: 0x8000_3100,
                main_dol_entry_point_address: 0x8000_3100,
                main_dol_bss_start_address: 0x8000_3300,
                apploader_entry_point_address: 0x8120_0000,
                apploader_code_size_bytes: 0x1800,
                apploader_trailer_size_bytes: 0x80,
            }
        }

        fn with_main_dol_offset(
            self,
            main_dol_offset_bytes: u32,
        ) -> Self {
            Self { main_dol_offset_bytes, ..self }
        }

        fn with_apploader_entry_point_address(
            self,
            apploader_entry_point_address: u32,
        ) -> Self {
            Self {
                apploader_entry_point_address,
                ..self
            }
        }

        fn with_fst_offset_bytes(
            self,
            fst_offset_bytes: u32,
        ) -> Self {
            Self { fst_offset_bytes, ..self }
        }

        fn with_apploader_size_bytes(
            self,
            apploader_code_size_bytes: u32,
            apploader_trailer_size_bytes: u32,
        ) -> Self {
            Self {
                apploader_code_size_bytes,
                apploader_trailer_size_bytes,
                ..self
            }
        }

        fn with_main_dol_entry_point_address(
            self,
            main_dol_entry_point_address: u32,
        ) -> Self {
            Self {
                main_dol_entry_point_address,
                ..self
            }
        }

        fn with_main_dol_text_load_address(
            self,
            main_dol_text_load_address: u32,
        ) -> Self {
            Self {
                main_dol_text_load_address,
                ..self
            }
        }

        fn with_main_dol_bss_start_address(
            self,
            main_dol_bss_start_address: u32,
        ) -> Self {
            Self {
                main_dol_bss_start_address,
                ..self
            }
        }

        const fn encrypted_title_key_bytes(self) -> [u8; 16] {
            self.encrypted_title_key_bytes
        }

        const fn title_id(self) -> u64 {
            self.title_id
        }

        const fn common_key_index(self) -> u8 {
            self.common_key_index
        }

        fn required_partition_data_size_bytes(self) -> usize {
            (self.main_dol_offset_bytes as usize + 0x14E)
                .max(self.fst_offset_bytes as usize + 0x500)
                .max(0x2440 + 0x20 + self.apploader_code_size_bytes as usize + self.apploader_trailer_size_bytes as usize)
                .max(0x40000)
        }

        fn encrypted_partition_data_bytes(
            self,
            partition_data_size_bytes: usize,
        ) -> Vec<u8> {
            let mut logical_partition_user_data_bytes = vec![0u8; partition_data_size_bytes];
            write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x420, self.main_dol_offset_bytes);
            write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x424, self.fst_offset_bytes);
            write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x428, 0x500);
            write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x42C, 0x900);
            write_fst_bytes(&mut logical_partition_user_data_bytes, self.fst_offset_bytes as usize, 0x500);
            logical_partition_user_data_bytes[0x2440..0x2450].copy_from_slice(&[
                b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
            ]);
            write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x2450, self.apploader_entry_point_address);
            write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x2454, self.apploader_code_size_bytes);
            write_big_endian_u32(&mut logical_partition_user_data_bytes, 0x2458, self.apploader_trailer_size_bytes);
            write_synthetic_apploader_body_bytes(
                &mut logical_partition_user_data_bytes,
                0x2460,
                self.apploader_code_size_bytes as usize,
                self.apploader_trailer_size_bytes as usize,
            );
            write_main_dol_bytes(
                &mut logical_partition_user_data_bytes,
                self.main_dol_offset_bytes as usize,
                self.main_dol_text_load_address,
                self.main_dol_entry_point_address,
                self.main_dol_bss_start_address,
            );

            let cluster_user_data_byte_count = 0x7C00usize;
            let cluster_count = logical_partition_user_data_bytes
                .len()
                .div_ceil(cluster_user_data_byte_count);
            let mut encrypted_partition_data_bytes = Vec::with_capacity(cluster_count * 0x8000);

            for cluster_index in 0..cluster_count {
                let cluster_user_data_start_offset = cluster_index * cluster_user_data_byte_count;
                let cluster_user_data_end_offset = (cluster_user_data_start_offset + cluster_user_data_byte_count).min(logical_partition_user_data_bytes.len());
                let mut cluster_hash_plaintext_bytes = vec![0u8; 0x400];
                let cluster_user_data_iv_bytes = [
                    self.cluster_user_data_iv_bytes[0].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[1].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[2].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[3].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[4].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[5].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[6].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[7].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[8].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[9].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[10].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[11].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[12].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[13].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[14].wrapping_add(cluster_index as u8),
                    self.cluster_user_data_iv_bytes[15].wrapping_add(cluster_index as u8),
                ];
                cluster_hash_plaintext_bytes[0x3D0..0x3E0].copy_from_slice(&cluster_user_data_iv_bytes);

                let mut cluster_user_data_plaintext_bytes = vec![0u8; cluster_user_data_byte_count];
                cluster_user_data_plaintext_bytes[..cluster_user_data_end_offset - cluster_user_data_start_offset]
                    .copy_from_slice(&logical_partition_user_data_bytes[cluster_user_data_start_offset..cluster_user_data_end_offset]);

                encrypted_partition_data_bytes.extend_from_slice(&aes128_cbc_encrypt_no_padding(self.title_key_bytes, [0; 16], &cluster_hash_plaintext_bytes));
                encrypted_partition_data_bytes.extend_from_slice(&aes128_cbc_encrypt_no_padding(
                    self.title_key_bytes,
                    cluster_user_data_iv_bytes,
                    &cluster_user_data_plaintext_bytes,
                ));
            }

            encrypted_partition_data_bytes
        }
    }

    fn write_big_endian_u32(
        disc_bytes: &mut [u8],
        byte_offset: usize,
        value: u32,
    ) {
        disc_bytes[byte_offset..byte_offset + 4].copy_from_slice(&value.to_be_bytes());
    }

    fn write_big_endian_u64(
        disc_bytes: &mut [u8],
        byte_offset: usize,
        value: u64,
    ) {
        disc_bytes[byte_offset..byte_offset + 8].copy_from_slice(&value.to_be_bytes());
    }

    fn write_main_dol_bytes(
        partition_user_data_bytes: &mut [u8],
        main_dol_offset: usize,
        main_dol_text_load_address: u32,
        main_dol_entry_point_address: u32,
        main_dol_bss_start_address: u32,
    ) {
        let main_dol_bytes = build_sample_main_dol_bytes(main_dol_text_load_address, main_dol_entry_point_address, main_dol_bss_start_address);
        partition_user_data_bytes[main_dol_offset..main_dol_offset + main_dol_bytes.len()].copy_from_slice(&main_dol_bytes);
    }

    fn write_fst_bytes(
        partition_user_data_bytes: &mut [u8],
        fst_offset: usize,
        fst_size_bytes: usize,
    ) {
        partition_user_data_bytes[fst_offset..fst_offset + fst_size_bytes].copy_from_slice(&build_sample_fst_bytes(fst_size_bytes));
    }

    fn write_synthetic_apploader_body_bytes(
        partition_user_data_bytes: &mut [u8],
        apploader_code_offset: usize,
        apploader_code_size_bytes: usize,
        apploader_trailer_size_bytes: usize,
    ) {
        for apploader_code_byte_index in 0..apploader_code_size_bytes {
            partition_user_data_bytes[apploader_code_offset + apploader_code_byte_index] = (apploader_code_byte_index % u8::MAX as usize) as u8;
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
            write_big_endian_u32(partition_user_data_bytes, apploader_code_offset + instruction_offset, instruction_word);
        }

        let apploader_trailer_offset = apploader_code_offset + apploader_code_size_bytes;
        for apploader_trailer_byte_index in 0..apploader_trailer_size_bytes {
            partition_user_data_bytes[apploader_trailer_offset + apploader_trailer_byte_index] = 0xC0 | ((apploader_trailer_byte_index % 0x20) as u8);
        }
    }

    fn build_sample_main_dol_bytes(
        text_load_address: u32,
        entry_point_address: u32,
        bss_start_address: u32,
    ) -> Vec<u8> {
        let mut dol_bytes = vec![0; 0x14E];
        write_big_endian_u32(&mut dol_bytes, 0x00, 0x100);
        write_big_endian_u32(&mut dol_bytes, 0x1C, 0x148);
        write_big_endian_u32(&mut dol_bytes, 0x48, text_load_address);
        write_big_endian_u32(&mut dol_bytes, 0x64, 0x8000_3200);
        write_big_endian_u32(&mut dol_bytes, 0x90, 0x48);
        write_big_endian_u32(&mut dol_bytes, 0xAC, 6);
        write_big_endian_u32(&mut dol_bytes, 0xD8, bss_start_address);
        write_big_endian_u32(&mut dol_bytes, 0xDC, 0x20);
        write_big_endian_u32(&mut dol_bytes, 0xE0, entry_point_address);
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

    fn build_sample_fst_bytes(fst_size_bytes: usize) -> Vec<u8> {
        (0..fst_size_bytes)
            .map(|fst_byte_index| 0x40 | ((fst_byte_index % 0x40) as u8))
            .collect()
    }

    fn write_instruction_word(
        destination_bytes: &mut [u8],
        offset: usize,
        instruction_word: u32,
    ) {
        write_big_endian_u32(destination_bytes, offset, instruction_word);
    }

    fn encrypt_title_key_bytes(
        common_key_bytes: [u8; 16],
        title_id: u64,
        title_key_bytes: [u8; 16],
    ) -> [u8; 16] {
        let mut title_key_initialization_vector_bytes = [0u8; 16];
        title_key_initialization_vector_bytes[..8].copy_from_slice(&title_id.to_be_bytes());
        let encrypted_title_key_bytes = aes128_cbc_encrypt_no_padding(common_key_bytes, title_key_initialization_vector_bytes, &title_key_bytes);
        let mut fixed_encrypted_title_key_bytes = [0u8; 16];
        fixed_encrypted_title_key_bytes.copy_from_slice(&encrypted_title_key_bytes);
        fixed_encrypted_title_key_bytes
    }

    fn aes128_cbc_encrypt_no_padding(
        key_bytes: [u8; 16],
        initialization_vector_bytes: [u8; 16],
        plaintext_bytes: &[u8],
    ) -> Vec<u8> {
        let cipher = aes::Aes128::new(aes::cipher::generic_array::GenericArray::from_slice(&key_bytes));
        let mut previous_ciphertext_block_bytes = initialization_vector_bytes;
        let mut encrypted_bytes = vec![0u8; plaintext_bytes.len()];

        for (block_index, plaintext_block_bytes) in plaintext_bytes.chunks_exact(16).enumerate() {
            let encrypted_block_offset = block_index * 16;
            let mut xored_block_bytes = [0u8; 16];
            for byte_index in 0..16 {
                xored_block_bytes[byte_index] = plaintext_block_bytes[byte_index] ^ previous_ciphertext_block_bytes[byte_index];
            }

            let mut encrypted_block = aes::cipher::generic_array::GenericArray::clone_from_slice(&xored_block_bytes);
            cipher.encrypt_block(&mut encrypted_block);
            encrypted_bytes[encrypted_block_offset..encrypted_block_offset + 16].copy_from_slice(&encrypted_block);
            previous_ciphertext_block_bytes.copy_from_slice(&encrypted_block);
        }

        encrypted_bytes
    }
}
