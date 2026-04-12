use common_errors::DolrusError;
use emulation_common_disc::DiscFormat;
use emulation_common_loader::GcWiiOpticalDiscLoader;
use emulation_powerpc_gekko::GekkoModel;

use crate::{GameCubeBootPath, GameCubeDiscIdentity, GameCubeIplLoadMetadata, GameCubeProgramLoadReport, GameCubeProgramLoadRequest};

#[derive(Debug, Default)]
pub struct GameCubeProgramLoader;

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
        let boot_path = match load_request.ipl_bytes() {
            Some(_) => GameCubeBootPath::IplThenOpticalDisc,
            None => GameCubeBootPath::OpticalDisc,
        };
        let ipl_metadata = match (load_request.ipl_source_path(), load_request.ipl_bytes()) {
            (Some(ipl_source_path), Some(ipl_bytes)) => Some(GameCubeIplLoadMetadata::new(ipl_source_path.clone(), ipl_bytes.len())),
            (None, None) => None,
            (Some(_), None) | (None, Some(_)) => {
                return Err(DolrusError::new(
                    "gamecube program loader expected IPL source path and bytes to either both be present or both be absent",
                ));
            }
        };

        Ok(GameCubeProgramLoadReport::new(
            boot_path,
            disc_load_report,
            disc_identity,
            ipl_metadata,
            GekkoModel::new(),
        ))
    }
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
        assert_eq!(load_report.disc_load_report().boot_image().source_path.as_str(), "games/zelda.gcm");
        assert_eq!(load_report.disc_load_report().disc_layout().format, DiscFormat::GameCubeOpticalDisc);
        assert_eq!(
            load_report.disc_load_report().disc_layout().digest,
            Some(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0xAB, 0xCD]))
        );
        assert_eq!(load_report.disc_identity().game_code(), "GZL");
        assert_eq!(load_report.disc_identity().region_code(), 'E');
        assert_eq!(load_report.disc_identity().maker_code(), "01");
        assert!(load_report.ipl_metadata().is_none());
        assert_eq!(load_report.cpu_model().cache_line_bytes, 32);
    }

    #[test]
    fn builds_gamecube_load_reports_with_ipl_metadata() {
        let disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GM8E01", "Mario Kart");
        let ipl_bytes = [0xFE; 256];
        let load_request = GameCubeProgramLoadRequest::new(VirtualPath::new("games/mariokart.gcm"), &disc_bytes)
            .with_ipl_bytes(VirtualPath::new("firmware/gc-ipl.bin"), &ipl_bytes);

        let load_report = GameCubeProgramLoader::build_load_report(load_request).unwrap();

        assert_eq!(load_report.boot_path(), GameCubeBootPath::IplThenOpticalDisc);
        assert_eq!(load_report.ipl_metadata().unwrap().source_path().as_str(), "firmware/gc-ipl.bin");
        assert_eq!(load_report.ipl_metadata().unwrap().byte_count(), 256);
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
