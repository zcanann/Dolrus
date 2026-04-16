use common_errors::DolrusError;
use emulation_common_loader::validate_gc_wii_boot_region_layout;

use crate::{WiiApploaderLoadMetadata, WiiDataPartitionLoadMetadata, WiiPartitionDataImage};

const WII_BOOT_HEADER_MAIN_DOL_OFFSET_OFFSET: usize = 0x0420;
const WII_BOOT_HEADER_FST_OFFSET_OFFSET: usize = 0x0424;
const WII_BOOT_HEADER_FST_SIZE_OFFSET: usize = 0x0428;
const WII_BOOT_HEADER_FST_MAXIMUM_SIZE_OFFSET: usize = 0x042C;
const WII_BOOT_METADATA_REQUIRED_BYTE_COUNT: usize = 0x245C;
const WII_APPLOADER_OFFSET_BYTES: u64 = 0x2440;
const WII_APPLOADER_BUILD_DATE_OFFSET: usize = WII_APPLOADER_OFFSET_BYTES as usize;
const WII_APPLOADER_BUILD_DATE_BYTE_COUNT: usize = 16;
const WII_APPLOADER_ENTRY_POINT_OFFSET: usize = 0x2450;
const WII_APPLOADER_CODE_SIZE_OFFSET: usize = 0x2454;
const WII_APPLOADER_TRAILER_SIZE_OFFSET: usize = 0x2458;
const WII_APPLOADER_HEADER_BYTE_COUNT: u64 = 0x20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiDecryptedPartitionBootMetadata {
    main_dol_offset_bytes: u64,
    main_dol_absolute_offset_bytes: u64,
    fst_offset_bytes: u64,
    fst_absolute_offset_bytes: u64,
    fst_size_bytes: u32,
    fst_maximum_size_bytes: u32,
    apploader: WiiApploaderLoadMetadata,
}

impl WiiDecryptedPartitionBootMetadata {
    pub(crate) const fn new(
        main_dol_offset_bytes: u64,
        main_dol_absolute_offset_bytes: u64,
        fst_offset_bytes: u64,
        fst_absolute_offset_bytes: u64,
        fst_size_bytes: u32,
        fst_maximum_size_bytes: u32,
        apploader: WiiApploaderLoadMetadata,
    ) -> Self {
        Self {
            main_dol_offset_bytes,
            main_dol_absolute_offset_bytes,
            fst_offset_bytes,
            fst_absolute_offset_bytes,
            fst_size_bytes,
            fst_maximum_size_bytes,
            apploader,
        }
    }

    pub const fn main_dol_offset_bytes(self) -> u64 {
        self.main_dol_offset_bytes
    }

    pub const fn main_dol_absolute_offset_bytes(self) -> u64 {
        self.main_dol_absolute_offset_bytes
    }

    pub const fn fst_offset_bytes(self) -> u64 {
        self.fst_offset_bytes
    }

    pub const fn fst_absolute_offset_bytes(self) -> u64 {
        self.fst_absolute_offset_bytes
    }

    pub const fn fst_size_bytes(self) -> u32 {
        self.fst_size_bytes
    }

    pub const fn fst_maximum_size_bytes(self) -> u32 {
        self.fst_maximum_size_bytes
    }

    pub const fn apploader(self) -> WiiApploaderLoadMetadata {
        self.apploader
    }

    pub const fn apploader_offset_bytes(self) -> u64 {
        self.apploader.offset_bytes()
    }

    pub const fn apploader_absolute_offset_bytes(self) -> u64 {
        self.apploader.absolute_offset_bytes()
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

    pub(crate) fn from_partition_data_image(
        partition_data_image: &WiiPartitionDataImage,
        partition_metadata: WiiDataPartitionLoadMetadata,
    ) -> Result<Self, DolrusError> {
        parse_wii_decrypted_partition_boot_metadata(
            "wii partition data image",
            partition_data_image.bytes(),
            partition_metadata.partition_header().data_size_bytes(),
            partition_metadata.partition_data_absolute_offset_bytes(),
        )
    }
}

pub(crate) fn parse_wii_decrypted_partition_boot_metadata(
    caller_label: &str,
    partition_data_bytes: &[u8],
    partition_data_size_bytes: u64,
    partition_data_absolute_offset_bytes: u64,
) -> Result<WiiDecryptedPartitionBootMetadata, DolrusError> {
    if partition_data_size_bytes < WII_BOOT_METADATA_REQUIRED_BYTE_COUNT as u64 {
        return Err(DolrusError::new(format!(
            "{caller_label} requires at least {WII_BOOT_METADATA_REQUIRED_BYTE_COUNT} bytes of partition data to inspect boot metadata but partition only declares {partition_data_size_bytes}"
        )));
    }

    let main_dol_offset_bytes = u64::from(read_big_endian_u32(caller_label, partition_data_bytes, WII_BOOT_HEADER_MAIN_DOL_OFFSET_OFFSET)?);
    let fst_offset_bytes = u64::from(read_big_endian_u32(caller_label, partition_data_bytes, WII_BOOT_HEADER_FST_OFFSET_OFFSET)?);
    let fst_size_bytes = read_big_endian_u32(caller_label, partition_data_bytes, WII_BOOT_HEADER_FST_SIZE_OFFSET)?;
    let fst_maximum_size_bytes = read_big_endian_u32(caller_label, partition_data_bytes, WII_BOOT_HEADER_FST_MAXIMUM_SIZE_OFFSET)?;
    let apploader_build_date_bytes = read_fixed_byte_array::<WII_APPLOADER_BUILD_DATE_BYTE_COUNT>(
        caller_label,
        partition_data_bytes,
        WII_APPLOADER_BUILD_DATE_OFFSET,
        "apploader build date",
    )?;
    let apploader_entry_point_address = read_big_endian_u32(caller_label, partition_data_bytes, WII_APPLOADER_ENTRY_POINT_OFFSET)?;
    let apploader_code_size_bytes = read_big_endian_u32(caller_label, partition_data_bytes, WII_APPLOADER_CODE_SIZE_OFFSET)?;
    let apploader_trailer_size_bytes = read_big_endian_u32(caller_label, partition_data_bytes, WII_APPLOADER_TRAILER_SIZE_OFFSET)?;
    let apploader_total_byte_count = WII_APPLOADER_HEADER_BYTE_COUNT + u64::from(apploader_code_size_bytes) + u64::from(apploader_trailer_size_bytes);

    validate_partition_data_region(caller_label, partition_data_size_bytes, main_dol_offset_bytes, 1, "main dol")?;
    validate_partition_data_region(caller_label, partition_data_size_bytes, fst_offset_bytes, u64::from(fst_size_bytes), "fst")?;
    validate_partition_data_region(
        caller_label,
        partition_data_size_bytes,
        WII_APPLOADER_OFFSET_BYTES,
        apploader_total_byte_count,
        "apploader",
    )?;
    validate_gc_wii_boot_region_layout(
        caller_label,
        main_dol_offset_bytes,
        None,
        fst_offset_bytes,
        fst_size_bytes,
        fst_maximum_size_bytes,
        WII_APPLOADER_OFFSET_BYTES,
        apploader_total_byte_count,
    )?;

    let apploader_absolute_offset_bytes = checked_add_u64(
        caller_label,
        partition_data_absolute_offset_bytes,
        WII_APPLOADER_OFFSET_BYTES,
        "apploader absolute offset",
    )?;
    let apploader = WiiApploaderLoadMetadata::new(
        WII_APPLOADER_OFFSET_BYTES,
        apploader_absolute_offset_bytes,
        apploader_build_date_bytes,
        apploader_entry_point_address,
        apploader_code_size_bytes,
        apploader_trailer_size_bytes,
        apploader_total_byte_count,
    );

    Ok(WiiDecryptedPartitionBootMetadata::new(
        main_dol_offset_bytes,
        checked_add_u64(
            caller_label,
            partition_data_absolute_offset_bytes,
            main_dol_offset_bytes,
            "main dol absolute offset",
        )?,
        fst_offset_bytes,
        checked_add_u64(caller_label, partition_data_absolute_offset_bytes, fst_offset_bytes, "fst absolute offset")?,
        fst_size_bytes,
        fst_maximum_size_bytes,
        apploader,
    ))
}

fn read_big_endian_u32(
    caller_label: &str,
    bytes: &[u8],
    byte_offset: usize,
) -> Result<u32, DolrusError> {
    let required_byte_count = byte_offset
        .checked_add(4)
        .ok_or_else(|| DolrusError::new(format!("{caller_label} byte offset overflowed")))?;
    if bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "{caller_label} requires at least {required_byte_count} bytes but only received {}",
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
    caller_label: &str,
    bytes: &[u8],
    byte_offset: usize,
    field_name: &str,
) -> Result<[u8; BYTE_COUNT], DolrusError> {
    let required_byte_count = byte_offset
        .checked_add(BYTE_COUNT)
        .ok_or_else(|| DolrusError::new(format!("{caller_label} {field_name} offset overflowed")))?;
    if bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "{caller_label} requires at least {required_byte_count} bytes to read {field_name} but only received {}",
            bytes.len()
        )));
    }

    let mut fixed_bytes = [0u8; BYTE_COUNT];
    fixed_bytes.copy_from_slice(&bytes[byte_offset..required_byte_count]);
    Ok(fixed_bytes)
}

fn validate_partition_data_region(
    caller_label: &str,
    partition_data_size_bytes: u64,
    region_offset_bytes: u64,
    region_size_bytes: u64,
    region_name: &str,
) -> Result<(), DolrusError> {
    let required_byte_count = region_offset_bytes
        .checked_add(region_size_bytes)
        .ok_or_else(|| DolrusError::new(format!("{caller_label} {region_name} required byte count overflowed")))?;
    if partition_data_size_bytes < required_byte_count {
        return Err(DolrusError::new(format!(
            "{caller_label} {region_name} requires {required_byte_count} bytes inside partition data but partition only declares {partition_data_size_bytes}"
        )));
    }

    Ok(())
}

fn checked_add_u64(
    caller_label: &str,
    left: u64,
    right: u64,
    field_name: &str,
) -> Result<u64, DolrusError> {
    left.checked_add(right)
        .ok_or_else(|| DolrusError::new(format!("{caller_label} {field_name} overflowed")))
}

#[cfg(test)]
mod tests {
    use emulation_common_disc::WiiPartitionHeader;

    use super::WiiDecryptedPartitionBootMetadata;
    use crate::wii_synthetic_disc_fixture::WiiEncryptedPartitionBootMetadataFixture;
    use crate::{WiiDataPartitionLoadMetadata, WiiPartitionDataImage, WiiPartitionTicket};

    fn build_partition_metadata() -> WiiDataPartitionLoadMetadata {
        WiiDataPartitionLoadMetadata::new(
            0,
            0,
            0x40020,
            0x50000,
            WiiPartitionTicket::new(
                [
                    0x10, 0x32, 0x54, 0x76, 0x98, 0xBA, 0xDC, 0xFE, 0x55, 0x44, 0x33, 0x22, 0x11, 0xAA, 0xBB, 0xCC,
                ],
                0x0001_0000_524D_4745,
                1,
            ),
            WiiPartitionHeader::new(0x100, 0x2C0, 0x80, 0x400, 0x1000, 0x20000, 0x40000),
        )
    }

    #[test]
    fn reconstructs_boot_metadata_from_a_decrypted_partition_image() {
        let fixture = WiiEncryptedPartitionBootMetadataFixture::new([0x42; 16], [0x24; 16], 0x0001_0000_524D_4745, 1);
        let partition_metadata = build_partition_metadata();
        let partition_data_image = WiiPartitionDataImage::new(fixture.build_partition_user_data_bytes());

        let boot_metadata = WiiDecryptedPartitionBootMetadata::from_partition_data_image(&partition_data_image, partition_metadata).unwrap();

        assert_eq!(boot_metadata.main_dol_offset_bytes(), 0x3000);
        assert_eq!(boot_metadata.main_dol_absolute_offset_bytes(), 0x73000);
        assert_eq!(boot_metadata.fst_offset_bytes(), 0x4000);
        assert_eq!(boot_metadata.fst_absolute_offset_bytes(), 0x74000);
        assert_eq!(boot_metadata.fst_size_bytes(), 0x500);
        assert_eq!(boot_metadata.fst_maximum_size_bytes(), 0x900);
        assert_eq!(boot_metadata.apploader_offset_bytes(), 0x2440);
        assert_eq!(boot_metadata.apploader_absolute_offset_bytes(), 0x72440);
        assert_eq!(boot_metadata.apploader_entry_point_address(), 0x8120_0000);
        assert_eq!(boot_metadata.apploader_code_size_bytes(), 0x1800);
        assert_eq!(boot_metadata.apploader_trailer_size_bytes(), 0x80);
    }
}
