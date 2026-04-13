use common_errors::DolrusError;
use emulation_common_disc::{DiscHeader, DiscLayout};

use crate::{BootImage, GcWiiOpticalDiscLoadReport, GcWiiOpticalDiscLoadRequest, LoadTarget};

#[derive(Debug, Default)]
pub struct GcWiiOpticalDiscLoader;

impl GcWiiOpticalDiscLoader {
    /// Validates shared GC/Wii optical-disc media and captures owner-facing metadata for later console-specific boot flows.
    pub fn build_load_report(load_request: GcWiiOpticalDiscLoadRequest<'_>) -> Result<GcWiiOpticalDiscLoadReport, DolrusError> {
        let disc_header = DiscHeader::parse(load_request.disc_bytes())?;
        let disc_layout = DiscLayout::from_disc_header(load_request.source_path().clone(), load_request.digest().cloned(), &disc_header);
        let boot_image = BootImage::new(LoadTarget::OpticalDisc, load_request.source_path().clone());

        Ok(GcWiiOpticalDiscLoadReport::new(
            boot_image,
            disc_layout,
            disc_header,
            load_request.disc_bytes().len(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use common_crypto::{DigestAlgorithm, DigestDescriptor};
    use common_filesystem::VirtualPath;
    use emulation_common_disc::{DISC_HEADER_REQUIRED_BYTE_COUNT, DiscFormat};

    use super::GcWiiOpticalDiscLoader;
    use crate::{GcWiiOpticalDiscLoadRequest, LoadTarget};

    #[test]
    fn builds_gamecube_disc_load_reports() {
        let disc_bytes = build_disc_header_bytes(DiscFormat::GameCubeOpticalDisc, *b"GZLE01", "The Wind Waker");
        let load_request = GcWiiOpticalDiscLoadRequest::new(VirtualPath::new("games/zelda.gcm"), &disc_bytes)
            .with_digest(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0xAB, 0xCD]));

        let load_report = GcWiiOpticalDiscLoader::build_load_report(load_request).unwrap();

        assert_eq!(load_report.boot_image().load_target(), LoadTarget::OpticalDisc);
        assert_eq!(load_report.boot_image().source_path().as_str(), "games/zelda.gcm");
        assert_eq!(load_report.disc_layout().format, DiscFormat::GameCubeOpticalDisc);
        assert_eq!(
            load_report.disc_layout().digest,
            Some(DigestDescriptor::new(DigestAlgorithm::Sha1, vec![0xAB, 0xCD]))
        );
        assert_eq!(load_report.disc_header().disc_id_text(), "GZLE01");
        assert_eq!(load_report.disc_header().game_title_text(), "The Wind Waker");
        assert_eq!(load_report.disc_byte_count(), DISC_HEADER_REQUIRED_BYTE_COUNT);
    }

    #[test]
    fn builds_wii_disc_load_reports_without_digest() {
        let disc_bytes = build_disc_header_bytes(DiscFormat::WiiOpticalDisc, *b"RMGE01", "Mario Galaxy");
        let load_report =
            GcWiiOpticalDiscLoader::build_load_report(GcWiiOpticalDiscLoadRequest::new(VirtualPath::new("games/galaxy.iso"), &disc_bytes)).unwrap();

        assert_eq!(load_report.disc_layout().format, DiscFormat::WiiOpticalDisc);
        assert_eq!(load_report.disc_layout().digest, None);
        assert_eq!(load_report.disc_header().disc_id_text(), "RMGE01");
        assert_eq!(load_report.disc_header().game_title_text(), "Mario Galaxy");
    }

    #[test]
    fn rejects_truncated_disc_headers() {
        let disc_bytes = [0u8; DISC_HEADER_REQUIRED_BYTE_COUNT - 1];
        let load_error =
            GcWiiOpticalDiscLoader::build_load_report(GcWiiOpticalDiscLoadRequest::new(VirtualPath::new("games/bad.iso"), &disc_bytes)).unwrap_err();

        assert_eq!(load_error.message(), "disc header requires at least 96 bytes but received 95");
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
