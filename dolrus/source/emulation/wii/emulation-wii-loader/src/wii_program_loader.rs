use common_errors::DolrusError;
use emulation_common_disc::DiscFormat;
use emulation_common_loader::GcWiiOpticalDiscLoader;
use emulation_powerpc_broadway::BroadwayModel;

use crate::{WiiBootPath, WiiDiscIdentity, WiiProgramLoadReport, WiiProgramLoadRequest};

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

        Ok(WiiProgramLoadReport::new(
            WiiBootPath::OpticalDisc,
            disc_load_report,
            disc_identity,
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
        let disc_bytes = build_disc_header_bytes(DiscFormat::WiiOpticalDisc, *b"RMGE01", "Mario Galaxy");
        let load_request = WiiProgramLoadRequest::new(VirtualPath::new("games/galaxy.iso"), &disc_bytes)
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
}
