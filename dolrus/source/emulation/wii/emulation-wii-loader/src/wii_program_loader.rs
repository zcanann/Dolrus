use common_errors::DolrusError;
use emulation_common_disc::{DiscFormat, WiiPartitionHeader, WiiPartitionKind, WiiPartitionTable};
use emulation_common_loader::GcWiiOpticalDiscLoader;
use emulation_powerpc_broadway::BroadwayModel;

use crate::{WiiBootPath, WiiDataPartitionLoadMetadata, WiiDiscIdentity, WiiPartitionTicket, WiiProgramLoadReport, WiiProgramLoadRequest};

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

        Ok(WiiProgramLoadReport::new(
            WiiBootPath::OpticalDisc,
            disc_load_report,
            disc_identity,
            data_partition_metadata,
            BroadwayModel::new(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use common_crypto::{DigestAlgorithm, DigestDescriptor};
    use common_filesystem::VirtualPath;
    use emulation_common_disc::{DISC_HEADER_REQUIRED_BYTE_COUNT, DiscFormat};
    use emulation_powerpc_core::PowerPcPrivilegeLevel;

    use super::WiiProgramLoader;
    use crate::{WiiBootPath, WiiProgramLoadRequest};

    #[test]
    fn builds_wii_optical_disc_load_reports() {
        let disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x50000, 0), (0x60000, 1)]);
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())
            .with_digest(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0xAB, 0xCD]));

        let load_report = WiiProgramLoader::build_load_report(load_request).unwrap();

        assert_eq!(load_report.boot_path(), WiiBootPath::OpticalDisc);
        assert_eq!(load_report.disc_load_report().boot_image().source_path.as_str(), "games/galaxy.iso");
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
                .format_version(),
            0
        );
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
                .ticket_id(),
            0x0123_4567_89AB_CDEF
        );
        assert_eq!(
            load_report
                .data_partition_metadata()
                .partition_ticket()
                .console_id(),
            0x89AB_CDEF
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
                .title_version(),
            3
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
        let disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x60000, 1)]);
        let load_error =
            WiiProgramLoader::build_load_report(WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())).unwrap_err();

        assert_eq!(
            load_error.message(),
            "wii program loader requires at least one data partition in the partition table"
        );
    }

    #[test]
    fn rejects_wii_discs_with_truncated_data_partition_headers() {
        let mut disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x50000, 0)]);
        disc_bytes.truncate(0x50000 + 0x2BF);

        let load_error =
            WiiProgramLoader::build_load_report(WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())).unwrap_err();

        assert_eq!(load_error.message(), "wii partition header requires at least 328384 bytes but received 328383");
    }

    #[test]
    fn rejects_wii_discs_with_truncated_data_partition_tickets() {
        let mut disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x50000, 0)]);
        disc_bytes.truncate(0x50000 + 0x2A3);

        let load_error =
            WiiProgramLoader::build_load_report(WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), disc_bytes.as_slice())).unwrap_err();

        assert_eq!(load_error.message(), "wii partition ticket requires at least 328356 bytes but received 328355");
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
    ) -> Vec<u8> {
        let partition_table_offset = 0x40020usize;
        let maximum_partition_offset = partition_entries
            .iter()
            .map(|(partition_offset_bytes, _)| *partition_offset_bytes as usize)
            .max()
            .unwrap_or(0);
        let disc_byte_count = (maximum_partition_offset + 0x20001).max(partition_table_offset + (partition_entries.len() * 8));
        let mut disc_bytes = vec![0u8; disc_byte_count];

        disc_bytes[..DISC_HEADER_REQUIRED_BYTE_COUNT].copy_from_slice(&build_disc_header_bytes(DiscFormat::WiiOpticalDisc, disc_id_bytes, game_title_text));
        write_big_endian_u32(&mut disc_bytes, 0x40000, partition_entries.len() as u32);
        write_big_endian_u32(&mut disc_bytes, 0x40004, (partition_table_offset as u32) >> 2);

        for (partition_index, (partition_offset_bytes, partition_kind_type_code)) in partition_entries.iter().enumerate() {
            let partition_table_entry_offset = partition_table_offset + (partition_index * 8);
            write_big_endian_u32(&mut disc_bytes, partition_table_entry_offset, partition_offset_bytes >> 2);
            write_big_endian_u32(&mut disc_bytes, partition_table_entry_offset + 4, *partition_kind_type_code);
            write_partition_header_bytes(&mut disc_bytes, *partition_offset_bytes as usize);
        }

        disc_bytes
    }

    fn write_partition_header_bytes(
        disc_bytes: &mut [u8],
        partition_offset: usize,
    ) {
        write_big_endian_u32(disc_bytes, partition_offset, 0x0001_0001);
        disc_bytes[partition_offset + 0x1BC] = 0;
        disc_bytes[partition_offset + 0x1BF..partition_offset + 0x1CF].copy_from_slice(&[
            0x10, 0x32, 0x54, 0x76, 0x98, 0xBA, 0xDC, 0xFE, 0x55, 0x44, 0x33, 0x22, 0x11, 0xAA, 0xBB, 0xCC,
        ]);
        write_big_endian_u64(disc_bytes, partition_offset + 0x1D0, 0x0123_4567_89AB_CDEF);
        write_big_endian_u32(disc_bytes, partition_offset + 0x1D8, 0x89AB_CDEF);
        write_big_endian_u64(disc_bytes, partition_offset + 0x1DC, 0x0001_0000_524D_4745);
        write_big_endian_u16(disc_bytes, partition_offset + 0x1E6, 3);
        disc_bytes[partition_offset + 0x1F1] = 1;
        write_big_endian_u32(disc_bytes, partition_offset + 0x2A4, 0x100);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2A8, 0x2C0 >> 2);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2AC, 0x80);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2B0, 0x400 >> 2);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2B4, 0x1000 >> 2);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2B8, 0x20000 >> 2);
        write_big_endian_u32(disc_bytes, partition_offset + 0x2BC, 0x40000 >> 2);
    }

    fn write_big_endian_u32(
        disc_bytes: &mut [u8],
        byte_offset: usize,
        value: u32,
    ) {
        disc_bytes[byte_offset..byte_offset + 4].copy_from_slice(&value.to_be_bytes());
    }

    fn write_big_endian_u16(
        disc_bytes: &mut [u8],
        byte_offset: usize,
        value: u16,
    ) {
        disc_bytes[byte_offset..byte_offset + 2].copy_from_slice(&value.to_be_bytes());
    }

    fn write_big_endian_u64(
        disc_bytes: &mut [u8],
        byte_offset: usize,
        value: u64,
    ) {
        disc_bytes[byte_offset..byte_offset + 8].copy_from_slice(&value.to_be_bytes());
    }
}
