use common_errors::DolrusError;
use emulation_common_loader::validate_gc_wii_boot_region_layout;

use crate::GameCubeApploaderLoadMetadata;

const GAMECUBE_BOOT_HEADER_MAIN_DOL_OFFSET_OFFSET: usize = 0x0420;
const GAMECUBE_BOOT_HEADER_FST_OFFSET_OFFSET: usize = 0x0424;
const GAMECUBE_BOOT_HEADER_FST_SIZE_OFFSET: usize = 0x0428;
const GAMECUBE_BOOT_HEADER_FST_MAXIMUM_SIZE_OFFSET: usize = 0x042C;
const GAMECUBE_BOOT_METADATA_REQUIRED_BYTE_COUNT: usize = 0x245C;
const GAMECUBE_APPLOADER_OFFSET_BYTES: u64 = 0x2440;
const GAMECUBE_APPLOADER_BUILD_DATE_OFFSET: usize = GAMECUBE_APPLOADER_OFFSET_BYTES as usize;
const GAMECUBE_APPLOADER_BUILD_DATE_BYTE_COUNT: usize = 16;
const GAMECUBE_APPLOADER_ENTRY_POINT_OFFSET: usize = 0x2450;
const GAMECUBE_APPLOADER_CODE_SIZE_OFFSET: usize = 0x2454;
const GAMECUBE_APPLOADER_TRAILER_SIZE_OFFSET: usize = 0x2458;
const GAMECUBE_APPLOADER_HEADER_BYTE_COUNT: u64 = 0x20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCubeDiscBootMetadata {
    main_dol_offset_bytes: u64,
    fst_offset_bytes: u64,
    fst_size_bytes: u32,
    fst_maximum_size_bytes: u32,
    apploader: GameCubeApploaderLoadMetadata,
}

impl GameCubeDiscBootMetadata {
    pub(crate) fn parse(disc_bytes: &[u8]) -> Result<Self, DolrusError> {
        if disc_bytes.len() < GAMECUBE_BOOT_METADATA_REQUIRED_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gamecube disc boot metadata requires at least {GAMECUBE_BOOT_METADATA_REQUIRED_BYTE_COUNT} bytes but disc only contains {}",
                disc_bytes.len()
            )));
        }

        let main_dol_offset_bytes = u64::from(read_big_endian_u32(disc_bytes, GAMECUBE_BOOT_HEADER_MAIN_DOL_OFFSET_OFFSET)?);
        let fst_offset_bytes = u64::from(read_big_endian_u32(disc_bytes, GAMECUBE_BOOT_HEADER_FST_OFFSET_OFFSET)?);
        let fst_size_bytes = read_big_endian_u32(disc_bytes, GAMECUBE_BOOT_HEADER_FST_SIZE_OFFSET)?;
        let fst_maximum_size_bytes = read_big_endian_u32(disc_bytes, GAMECUBE_BOOT_HEADER_FST_MAXIMUM_SIZE_OFFSET)?;
        let apploader_build_date_bytes =
            read_fixed_byte_array::<GAMECUBE_APPLOADER_BUILD_DATE_BYTE_COUNT>(disc_bytes, GAMECUBE_APPLOADER_BUILD_DATE_OFFSET, "apploader build date")?;
        let apploader_entry_point_address = read_big_endian_u32(disc_bytes, GAMECUBE_APPLOADER_ENTRY_POINT_OFFSET)?;
        let apploader_code_size_bytes = read_big_endian_u32(disc_bytes, GAMECUBE_APPLOADER_CODE_SIZE_OFFSET)?;
        let apploader_trailer_size_bytes = read_big_endian_u32(disc_bytes, GAMECUBE_APPLOADER_TRAILER_SIZE_OFFSET)?;
        let apploader_total_byte_count = GAMECUBE_APPLOADER_HEADER_BYTE_COUNT + u64::from(apploader_code_size_bytes) + u64::from(apploader_trailer_size_bytes);

        validate_disc_region(disc_bytes.len() as u64, main_dol_offset_bytes, 1, "main dol")?;
        validate_disc_region(disc_bytes.len() as u64, fst_offset_bytes, u64::from(fst_size_bytes), "fst")?;
        validate_disc_region(
            disc_bytes.len() as u64,
            GAMECUBE_APPLOADER_OFFSET_BYTES,
            apploader_total_byte_count,
            "apploader",
        )?;
        validate_gc_wii_boot_region_layout(
            "gamecube disc boot metadata",
            main_dol_offset_bytes,
            None,
            fst_offset_bytes,
            fst_size_bytes,
            fst_maximum_size_bytes,
            GAMECUBE_APPLOADER_OFFSET_BYTES,
            apploader_total_byte_count,
        )?;

        Ok(Self {
            main_dol_offset_bytes,
            fst_offset_bytes,
            fst_size_bytes,
            fst_maximum_size_bytes,
            apploader: GameCubeApploaderLoadMetadata::new(
                GAMECUBE_APPLOADER_OFFSET_BYTES,
                apploader_build_date_bytes,
                apploader_entry_point_address,
                apploader_code_size_bytes,
                apploader_trailer_size_bytes,
                apploader_total_byte_count,
            ),
        })
    }

    pub const fn main_dol_offset_bytes(self) -> u64 {
        self.main_dol_offset_bytes
    }

    pub const fn fst_offset_bytes(self) -> u64 {
        self.fst_offset_bytes
    }

    pub const fn fst_size_bytes(self) -> u32 {
        self.fst_size_bytes
    }

    pub const fn fst_maximum_size_bytes(self) -> u32 {
        self.fst_maximum_size_bytes
    }

    pub const fn apploader(self) -> GameCubeApploaderLoadMetadata {
        self.apploader
    }

    pub const fn apploader_offset_bytes(self) -> u64 {
        self.apploader.offset_bytes()
    }

    pub const fn apploader_build_date_bytes(self) -> [u8; 16] {
        self.apploader.build_date_bytes()
    }

    pub fn apploader_build_date_text(self) -> String {
        self.apploader.build_date_text()
    }

    pub const fn apploader_entry_point_address(self) -> u32 {
        self.apploader.entry_point_address()
    }

    pub const fn apploader_code_size_bytes(self) -> u32 {
        self.apploader.code_size_bytes()
    }

    pub const fn apploader_trailer_size_bytes(self) -> u32 {
        self.apploader.trailer_size_bytes()
    }

    pub const fn apploader_total_byte_count(self) -> u64 {
        self.apploader.total_byte_count()
    }
}

fn read_big_endian_u32(
    bytes: &[u8],
    byte_offset: usize,
) -> Result<u32, DolrusError> {
    let required_byte_count = byte_offset
        .checked_add(4)
        .ok_or_else(|| DolrusError::new("gamecube disc boot metadata byte offset overflowed"))?;
    if bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "gamecube disc boot metadata requires at least {required_byte_count} bytes but only received {}",
            bytes.len()
        )));
    }

    Ok(u32::from_be_bytes([
        bytes[byte_offset],
        bytes[byte_offset + 1],
        bytes[byte_offset + 2],
        bytes[byte_offset + 3],
    ]))
}

fn read_fixed_byte_array<const BYTE_COUNT: usize>(
    bytes: &[u8],
    byte_offset: usize,
    field_name: &str,
) -> Result<[u8; BYTE_COUNT], DolrusError> {
    let required_byte_count = byte_offset
        .checked_add(BYTE_COUNT)
        .ok_or_else(|| DolrusError::new(format!("gamecube disc boot metadata {field_name} offset overflowed")))?;
    if bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "gamecube disc boot metadata requires at least {required_byte_count} bytes to read {field_name} but only received {}",
            bytes.len()
        )));
    }

    let mut fixed_bytes = [0u8; BYTE_COUNT];
    fixed_bytes.copy_from_slice(&bytes[byte_offset..required_byte_count]);
    Ok(fixed_bytes)
}

fn validate_disc_region(
    disc_byte_count: u64,
    region_offset_bytes: u64,
    region_size_bytes: u64,
    region_name: &str,
) -> Result<(), DolrusError> {
    let required_byte_count = region_offset_bytes
        .checked_add(region_size_bytes)
        .ok_or_else(|| DolrusError::new(format!("gamecube disc boot metadata {region_name} required byte count overflowed")))?;
    if disc_byte_count < required_byte_count {
        return Err(DolrusError::new(format!(
            "gamecube disc boot metadata {region_name} requires {required_byte_count} bytes inside the disc image but disc only contains {disc_byte_count}"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::GameCubeDiscBootMetadata;

    #[test]
    fn parses_gamecube_disc_boot_metadata() {
        let disc_bytes = build_disc_boot_bytes(0x3000, 0x4000, 0x500, 0x900, 0x1800, 0x80);

        let boot_metadata = GameCubeDiscBootMetadata::parse(&disc_bytes).unwrap();

        assert_eq!(boot_metadata.main_dol_offset_bytes(), 0x3000);
        assert_eq!(boot_metadata.fst_offset_bytes(), 0x4000);
        assert_eq!(boot_metadata.fst_size_bytes(), 0x500);
        assert_eq!(boot_metadata.fst_maximum_size_bytes(), 0x900);
        assert_eq!(boot_metadata.apploader_offset_bytes(), 0x2440);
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
    }

    #[test]
    fn rejects_truncated_disc_images_before_the_boot_header_window() {
        let parse_error = GameCubeDiscBootMetadata::parse(&vec![0u8; 0x245B]).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "gamecube disc boot metadata requires at least 9308 bytes but disc only contains 9307"
        );
    }

    #[test]
    fn rejects_fst_regions_that_extend_past_the_disc_image() {
        let disc_bytes = build_disc_boot_bytes(0x3000, 0x4000, 0x500, 0x900, 0x1800, 0x80);
        let mut truncated_disc_bytes = disc_bytes;
        truncated_disc_bytes.truncate(0x4400);

        let parse_error = GameCubeDiscBootMetadata::parse(&truncated_disc_bytes).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "gamecube disc boot metadata fst requires 17664 bytes inside the disc image but disc only contains 17408"
        );
    }

    #[test]
    fn rejects_fst_sizes_that_exceed_the_reserved_maximum() {
        let parse_error = GameCubeDiscBootMetadata::parse(&build_disc_boot_bytes(0x3000, 0x4000, 0x900, 0x500, 0x1800, 0x80)).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "gamecube disc boot metadata fst size 2304 exceeds its reserved maximum 1280"
        );
    }

    fn build_disc_boot_bytes(
        main_dol_offset_bytes: u32,
        fst_offset_bytes: u32,
        fst_size_bytes: u32,
        fst_maximum_size_bytes: u32,
        apploader_code_size_bytes: u32,
        apploader_trailer_size_bytes: u32,
    ) -> Vec<u8> {
        let apploader_total_byte_count = 0x20usize + apploader_code_size_bytes as usize + apploader_trailer_size_bytes as usize;
        let disc_byte_count = (0x2440usize + apploader_total_byte_count).max((fst_offset_bytes + fst_size_bytes) as usize);
        let mut disc_bytes = vec![0u8; disc_byte_count];

        write_big_endian_u32(&mut disc_bytes, 0x420, main_dol_offset_bytes);
        write_big_endian_u32(&mut disc_bytes, 0x424, fst_offset_bytes);
        write_big_endian_u32(&mut disc_bytes, 0x428, fst_size_bytes);
        write_big_endian_u32(&mut disc_bytes, 0x42C, fst_maximum_size_bytes);
        disc_bytes[0x2440..0x2450].copy_from_slice(&[
            b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
        ]);
        write_big_endian_u32(&mut disc_bytes, 0x2450, 0x8120_0000);
        write_big_endian_u32(&mut disc_bytes, 0x2454, apploader_code_size_bytes);
        write_big_endian_u32(&mut disc_bytes, 0x2458, apploader_trailer_size_bytes);

        disc_bytes
    }

    fn write_big_endian_u32(
        bytes: &mut [u8],
        byte_offset: usize,
        value: u32,
    ) {
        bytes[byte_offset..byte_offset + 4].copy_from_slice(&value.to_be_bytes());
    }
}
