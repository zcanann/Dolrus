use std::convert::TryFrom;

use aes::Aes128;
use aes::cipher::{BlockDecrypt, KeyInit, generic_array::GenericArray};
use common_errors::DolrusError;
use emulation_common_loader::validate_gc_wii_boot_region_layout;

use crate::{
    WiiApploaderImage, WiiApploaderLoadMetadata, WiiDataPartitionLoadMetadata, WiiDecryptedPartitionBootMetadata, WiiPartitionDataImage,
    WiiPartitionDecryptionKeys,
};

const WII_AES_BLOCK_BYTE_COUNT: usize = 16;
const WII_PARTITION_DATA_CLUSTER_BYTE_COUNT: usize = 0x8000;
const WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT: usize = 0x0400;
const WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT: usize = 0x7C00;
const WII_PARTITION_DATA_CLUSTER_USER_DATA_IV_OFFSET: usize = 0x03D0;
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

#[derive(Debug, Default)]
pub(crate) struct WiiEncryptedPartitionDataReader;

impl WiiEncryptedPartitionDataReader {
    /// Decrypts the first Wii data cluster and extracts the boot DOL, FST, and apploader coordinates.
    pub(crate) fn read_boot_metadata(
        disc_bytes: &[u8],
        partition_metadata: WiiDataPartitionLoadMetadata,
        decryption_keys: &WiiPartitionDecryptionKeys,
    ) -> Result<WiiDecryptedPartitionBootMetadata, DolrusError> {
        if partition_metadata.partition_header().data_size_bytes() < WII_BOOT_METADATA_REQUIRED_BYTE_COUNT as u64 {
            return Err(DolrusError::new(format!(
                "wii encrypted partition data reader requires at least {WII_BOOT_METADATA_REQUIRED_BYTE_COUNT} bytes of partition data to inspect boot metadata but partition only declares {}",
                partition_metadata.partition_header().data_size_bytes()
            )));
        }

        let first_cluster_user_data = read_cluster_user_data(disc_bytes, partition_metadata, decryption_keys, 0)?;
        let main_dol_offset_bytes = u64::from(read_big_endian_u32(&first_cluster_user_data, WII_BOOT_HEADER_MAIN_DOL_OFFSET_OFFSET)?);
        let fst_offset_bytes = u64::from(read_big_endian_u32(&first_cluster_user_data, WII_BOOT_HEADER_FST_OFFSET_OFFSET)?);
        let fst_size_bytes = read_big_endian_u32(&first_cluster_user_data, WII_BOOT_HEADER_FST_SIZE_OFFSET)?;
        let fst_maximum_size_bytes = read_big_endian_u32(&first_cluster_user_data, WII_BOOT_HEADER_FST_MAXIMUM_SIZE_OFFSET)?;
        let apploader_build_date_bytes =
            read_fixed_byte_array::<WII_APPLOADER_BUILD_DATE_BYTE_COUNT>(&first_cluster_user_data, WII_APPLOADER_BUILD_DATE_OFFSET, "apploader build date")?;
        let apploader_entry_point_address = read_big_endian_u32(&first_cluster_user_data, WII_APPLOADER_ENTRY_POINT_OFFSET)?;
        let apploader_code_size_bytes = read_big_endian_u32(&first_cluster_user_data, WII_APPLOADER_CODE_SIZE_OFFSET)?;
        let apploader_trailer_size_bytes = read_big_endian_u32(&first_cluster_user_data, WII_APPLOADER_TRAILER_SIZE_OFFSET)?;
        let apploader_total_byte_count = WII_APPLOADER_HEADER_BYTE_COUNT + u64::from(apploader_code_size_bytes) + u64::from(apploader_trailer_size_bytes);

        validate_partition_data_region(partition_metadata.partition_header().data_size_bytes(), main_dol_offset_bytes, 1, "main dol")?;
        validate_partition_data_region(
            partition_metadata.partition_header().data_size_bytes(),
            fst_offset_bytes,
            u64::from(fst_size_bytes),
            "fst",
        )?;
        validate_partition_data_region(
            partition_metadata.partition_header().data_size_bytes(),
            WII_APPLOADER_OFFSET_BYTES,
            apploader_total_byte_count,
            "apploader",
        )?;
        validate_gc_wii_boot_region_layout(
            "wii encrypted partition data reader",
            main_dol_offset_bytes,
            None,
            fst_offset_bytes,
            fst_size_bytes,
            fst_maximum_size_bytes,
            WII_APPLOADER_OFFSET_BYTES,
            apploader_total_byte_count,
        )?;

        let partition_data_absolute_offset_bytes = partition_metadata.partition_data_absolute_offset_bytes();
        let apploader_absolute_offset_bytes = checked_add_u64(partition_data_absolute_offset_bytes, WII_APPLOADER_OFFSET_BYTES, "apploader absolute offset")?;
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
            checked_add_u64(partition_data_absolute_offset_bytes, main_dol_offset_bytes, "main dol absolute offset")?,
            fst_offset_bytes,
            checked_add_u64(partition_data_absolute_offset_bytes, fst_offset_bytes, "fst absolute offset")?,
            fst_size_bytes,
            fst_maximum_size_bytes,
            apploader,
        ))
    }

    /// Decrypts the Wii apploader header/body/trailer bytes from the logical partition-data stream.
    pub(crate) fn read_apploader_image(
        disc_bytes: &[u8],
        partition_metadata: WiiDataPartitionLoadMetadata,
        decryption_keys: &WiiPartitionDecryptionKeys,
        apploader_metadata: WiiApploaderLoadMetadata,
    ) -> Result<WiiApploaderImage, DolrusError> {
        let apploader_bytes = read_partition_data_bytes(
            disc_bytes,
            partition_metadata,
            decryption_keys,
            apploader_metadata.offset_bytes(),
            apploader_metadata.total_byte_count(),
            "apploader",
        )?;

        Ok(WiiApploaderImage::new(apploader_metadata, apploader_bytes))
    }

    /// Decrypts the entire logical data-partition stream for early machine boot servicing.
    pub(crate) fn read_data_partition_image(
        disc_bytes: &[u8],
        partition_metadata: WiiDataPartitionLoadMetadata,
        decryption_keys: &WiiPartitionDecryptionKeys,
    ) -> Result<WiiPartitionDataImage, DolrusError> {
        let partition_data_bytes = read_partition_data_bytes(
            disc_bytes,
            partition_metadata,
            decryption_keys,
            0,
            partition_metadata.partition_header().data_size_bytes(),
            "data partition",
        )?;

        Ok(WiiPartitionDataImage::new(partition_data_bytes))
    }
}

fn read_cluster_user_data(
    disc_bytes: &[u8],
    partition_metadata: WiiDataPartitionLoadMetadata,
    decryption_keys: &WiiPartitionDecryptionKeys,
    cluster_index: u64,
) -> Result<Vec<u8>, DolrusError> {
    let encrypted_title_key_bytes = partition_metadata
        .partition_ticket()
        .encrypted_title_key_bytes();
    let common_key_index = partition_metadata.partition_ticket().common_key_index();
    let common_key_bytes = decryption_keys
        .common_key_bytes_for_index(common_key_index)
        .ok_or_else(|| {
            DolrusError::new(format!(
                "wii encrypted partition data reader requires a common key for index {common_key_index}"
            ))
        })?;
    let decrypted_title_key_bytes = aes128_cbc_decrypt_no_padding(
        &common_key_bytes,
        &partition_metadata
            .partition_ticket()
            .title_key_initialization_vector_bytes(),
        &encrypted_title_key_bytes,
    )?;
    let title_key_bytes = read_fixed_byte_array(&decrypted_title_key_bytes, 0, "decrypted title key")?;
    let cluster_relative_offset_bytes = cluster_index
        .checked_mul(WII_PARTITION_DATA_CLUSTER_BYTE_COUNT as u64)
        .ok_or_else(|| DolrusError::new("wii encrypted partition data reader cluster offset overflowed"))?;
    let cluster_absolute_offset_bytes = checked_add_u64(
        partition_metadata.partition_data_absolute_offset_bytes(),
        cluster_relative_offset_bytes,
        "partition data cluster absolute offset",
    )?;
    let cluster_absolute_offset = usize::try_from(cluster_absolute_offset_bytes).map_err(|_| {
        DolrusError::new(format!(
            "wii encrypted partition data reader cluster absolute offset {cluster_absolute_offset_bytes} does not fit in host usize"
        ))
    })?;
    let cluster_required_byte_count = cluster_absolute_offset
        .checked_add(WII_PARTITION_DATA_CLUSTER_BYTE_COUNT)
        .ok_or_else(|| DolrusError::new("wii encrypted partition data reader cluster required byte count overflowed"))?;
    if disc_bytes.len() < cluster_required_byte_count {
        return Err(DolrusError::new(format!(
            "wii encrypted partition data reader requires at least {cluster_required_byte_count} bytes to read encrypted cluster {cluster_index} but disc only contains {}",
            disc_bytes.len()
        )));
    }

    let encrypted_cluster_bytes = &disc_bytes[cluster_absolute_offset..cluster_required_byte_count];
    let decrypted_hash_bytes = aes128_cbc_decrypt_no_padding(
        &title_key_bytes,
        &[0; WII_AES_BLOCK_BYTE_COUNT],
        &encrypted_cluster_bytes[..WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT],
    )?;
    let cluster_user_data_iv_bytes = read_fixed_byte_array(&decrypted_hash_bytes, WII_PARTITION_DATA_CLUSTER_USER_DATA_IV_OFFSET, "cluster user-data iv")?;

    aes128_cbc_decrypt_no_padding(
        &title_key_bytes,
        &cluster_user_data_iv_bytes,
        &encrypted_cluster_bytes
            [WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT..WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT + WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT],
    )
}

fn read_partition_data_bytes(
    disc_bytes: &[u8],
    partition_metadata: WiiDataPartitionLoadMetadata,
    decryption_keys: &WiiPartitionDecryptionKeys,
    region_offset_bytes: u64,
    region_byte_count: u64,
    region_name: &str,
) -> Result<Vec<u8>, DolrusError> {
    validate_partition_data_region(
        partition_metadata.partition_header().data_size_bytes(),
        region_offset_bytes,
        region_byte_count,
        region_name,
    )?;

    if region_byte_count == 0 {
        return Ok(Vec::new());
    }

    let first_cluster_index = region_offset_bytes / WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT as u64;
    let last_region_byte_index = region_offset_bytes
        .checked_add(region_byte_count - 1)
        .ok_or_else(|| DolrusError::new(format!("wii encrypted partition data reader {region_name} last byte index overflowed")))?;
    let last_cluster_index = last_region_byte_index / WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT as u64;
    let region_byte_offset_within_first_cluster =
        usize::try_from(region_offset_bytes % WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT as u64).map_err(|_| {
            DolrusError::new(format!(
                "wii encrypted partition data reader {region_name} cluster-relative byte offset does not fit in host usize"
            ))
        })?;
    let region_byte_count_usize = usize::try_from(region_byte_count).map_err(|_| {
        DolrusError::new(format!(
            "wii encrypted partition data reader {region_name} byte count {region_byte_count} does not fit in host usize"
        ))
    })?;
    let cluster_count = usize::try_from(last_cluster_index - first_cluster_index + 1).map_err(|_| {
        DolrusError::new(format!(
            "wii encrypted partition data reader {region_name} cluster span does not fit in host usize"
        ))
    })?;
    let mut logical_partition_bytes = Vec::with_capacity(cluster_count * WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT);

    for cluster_span_index in 0..cluster_count {
        let cluster_index = first_cluster_index
            .checked_add(cluster_span_index as u64)
            .ok_or_else(|| DolrusError::new(format!("wii encrypted partition data reader {region_name} cluster index overflowed")))?;
        logical_partition_bytes.extend_from_slice(&read_cluster_user_data(disc_bytes, partition_metadata, decryption_keys, cluster_index)?);
    }

    let required_logical_byte_count = region_byte_offset_within_first_cluster
        .checked_add(region_byte_count_usize)
        .ok_or_else(|| DolrusError::new(format!("wii encrypted partition data reader {region_name} logical byte count overflowed")))?;
    if logical_partition_bytes.len() < required_logical_byte_count {
        return Err(DolrusError::new(format!(
            "wii encrypted partition data reader {region_name} requires at least {required_logical_byte_count} decrypted logical bytes but only produced {}",
            logical_partition_bytes.len()
        )));
    }

    Ok(logical_partition_bytes[region_byte_offset_within_first_cluster..required_logical_byte_count].to_vec())
}

fn aes128_cbc_decrypt_no_padding(
    key_bytes: &[u8; WII_AES_BLOCK_BYTE_COUNT],
    initialization_vector_bytes: &[u8; WII_AES_BLOCK_BYTE_COUNT],
    encrypted_bytes: &[u8],
) -> Result<Vec<u8>, DolrusError> {
    if encrypted_bytes.len() % WII_AES_BLOCK_BYTE_COUNT != 0 {
        return Err(DolrusError::new(format!(
            "wii encrypted partition data reader expected AES-CBC input length to be a multiple of {WII_AES_BLOCK_BYTE_COUNT} bytes but received {}",
            encrypted_bytes.len()
        )));
    }

    let cipher = Aes128::new(GenericArray::from_slice(key_bytes));
    let mut previous_ciphertext_block_bytes = *initialization_vector_bytes;
    let mut decrypted_bytes = vec![0u8; encrypted_bytes.len()];

    for (block_index, encrypted_block_bytes) in encrypted_bytes
        .chunks_exact(WII_AES_BLOCK_BYTE_COUNT)
        .enumerate()
    {
        let mut decrypted_block = GenericArray::clone_from_slice(encrypted_block_bytes);
        cipher.decrypt_block(&mut decrypted_block);

        let decrypted_block_offset = block_index * WII_AES_BLOCK_BYTE_COUNT;
        for byte_index in 0..WII_AES_BLOCK_BYTE_COUNT {
            decrypted_bytes[decrypted_block_offset + byte_index] = decrypted_block[byte_index] ^ previous_ciphertext_block_bytes[byte_index];
        }

        previous_ciphertext_block_bytes.copy_from_slice(encrypted_block_bytes);
    }

    Ok(decrypted_bytes)
}

fn read_big_endian_u32(
    bytes: &[u8],
    byte_offset: usize,
) -> Result<u32, DolrusError> {
    let required_byte_count = byte_offset
        .checked_add(4)
        .ok_or_else(|| DolrusError::new("wii encrypted partition data reader byte offset overflowed"))?;
    if bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "wii encrypted partition data reader requires at least {required_byte_count} bytes but only received {}",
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
        .ok_or_else(|| DolrusError::new(format!("wii encrypted partition data reader {field_name} offset overflowed")))?;
    if bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "wii encrypted partition data reader requires at least {required_byte_count} bytes to read {field_name} but only received {}",
            bytes.len()
        )));
    }

    let mut fixed_bytes = [0u8; BYTE_COUNT];
    fixed_bytes.copy_from_slice(&bytes[byte_offset..required_byte_count]);
    Ok(fixed_bytes)
}

fn checked_add_u64(
    left: u64,
    right: u64,
    field_name: &str,
) -> Result<u64, DolrusError> {
    left.checked_add(right)
        .ok_or_else(|| DolrusError::new(format!("wii encrypted partition data reader {field_name} overflowed")))
}

fn validate_partition_data_region(
    partition_data_size_bytes: u64,
    region_offset_bytes: u64,
    region_size_bytes: u64,
    region_name: &str,
) -> Result<(), DolrusError> {
    let required_byte_count = region_offset_bytes
        .checked_add(region_size_bytes)
        .ok_or_else(|| DolrusError::new(format!("wii encrypted partition data reader {region_name} required byte count overflowed")))?;
    if partition_data_size_bytes < required_byte_count {
        return Err(DolrusError::new(format!(
            "wii encrypted partition data reader {region_name} requires {required_byte_count} bytes inside partition data but partition only declares {partition_data_size_bytes}"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use emulation_common_disc::{WiiPartitionHeader, WiiPartitionKind, WiiPartitionTable};

    use super::{WII_APPLOADER_HEADER_BYTE_COUNT, WII_APPLOADER_OFFSET_BYTES, WII_PARTITION_DATA_CLUSTER_BYTE_COUNT, WiiEncryptedPartitionDataReader};
    use crate::wii_synthetic_disc_fixture::{WiiEncryptedPartitionBootMetadataFixture, build_wii_disc_bytes};
    use crate::{WiiDataPartitionLoadMetadata, WiiPartitionDecryptionKeys, WiiPartitionTicket};

    const COMMON_KEY_BYTES: [u8; 16] = [0x42; 16];
    const TITLE_KEY_BYTES: [u8; 16] = [0x24; 16];
    const TITLE_ID: u64 = 0x0001_0000_524D_4745;

    fn build_data_partition_fixture(fixture: WiiEncryptedPartitionBootMetadataFixture) -> (Vec<u8>, WiiDataPartitionLoadMetadata) {
        let disc_bytes = build_wii_disc_bytes(*b"RMGE01", "Mario Galaxy", &[(0x50000, 0)], Some(fixture));
        let partition_table = WiiPartitionTable::parse(&disc_bytes).unwrap();
        let data_partition_entry = partition_table
            .first_partition_of_kind(WiiPartitionKind::Data)
            .unwrap();
        let data_partition_ticket = WiiPartitionTicket::parse(&disc_bytes, data_partition_entry.partition_offset_bytes()).unwrap();
        let data_partition_header = WiiPartitionHeader::parse(&disc_bytes, data_partition_entry.partition_offset_bytes()).unwrap();
        let partition_metadata =
            WiiDataPartitionLoadMetadata::from_partition_table_entry_and_header(data_partition_entry, data_partition_ticket, data_partition_header);

        (disc_bytes, partition_metadata)
    }

    #[test]
    fn decrypts_first_cluster_and_extracts_boot_metadata() {
        let (disc_bytes, partition_metadata) =
            build_data_partition_fixture(WiiEncryptedPartitionBootMetadataFixture::new(COMMON_KEY_BYTES, TITLE_KEY_BYTES, TITLE_ID, 1));
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, COMMON_KEY_BYTES);

        let boot_metadata = WiiEncryptedPartitionDataReader::read_boot_metadata(&disc_bytes, partition_metadata, &decryption_keys).unwrap();

        assert_eq!(boot_metadata.main_dol_offset_bytes(), 0x3000);
        assert_eq!(
            boot_metadata.main_dol_absolute_offset_bytes(),
            partition_metadata.partition_data_absolute_offset_bytes() + 0x3000
        );
        assert_eq!(boot_metadata.fst_offset_bytes(), 0x4000);
        assert_eq!(
            boot_metadata.fst_absolute_offset_bytes(),
            partition_metadata.partition_data_absolute_offset_bytes() + 0x4000
        );
        assert_eq!(boot_metadata.fst_size_bytes(), 0x500);
        assert_eq!(boot_metadata.fst_maximum_size_bytes(), 0x900);
        assert_eq!(boot_metadata.apploader_offset_bytes(), 0x2440);
        assert_eq!(
            boot_metadata.apploader_absolute_offset_bytes(),
            partition_metadata.partition_data_absolute_offset_bytes() + 0x2440
        );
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
        let apploader_image =
            WiiEncryptedPartitionDataReader::read_apploader_image(&disc_bytes, partition_metadata, &decryption_keys, boot_metadata.apploader()).unwrap();
        assert_eq!(apploader_image.load_metadata(), boot_metadata.apploader());
        assert_eq!(apploader_image.byte_count(), 0x18A0);
        assert_eq!(
            &apploader_image.bytes()[..WII_APPLOADER_HEADER_BYTE_COUNT as usize],
            &[
                b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0, 0x81, 0x20, 0x00, 0x00, 0x00, 0x00, 0x18, 0x00, 0x00, 0x00, 0x00,
                0x80, 0, 0, 0, 0,
            ]
        );
    }

    #[test]
    fn reads_apploader_image_across_multiple_clusters() {
        let apploader_code_size_bytes = 0x5800;
        let apploader_trailer_size_bytes = 0x80;
        let fixture = WiiEncryptedPartitionBootMetadataFixture::new(COMMON_KEY_BYTES, TITLE_KEY_BYTES, TITLE_ID, 1)
            .with_partition_data_size_bytes(0x10000)
            .with_main_dol_offset(0x9000)
            .with_fst_offset_bytes(0xA000)
            .with_apploader_size_bytes(apploader_code_size_bytes, apploader_trailer_size_bytes);
        let logical_partition_user_data_bytes = fixture.build_partition_user_data_bytes();
        let (disc_bytes, partition_metadata) = build_data_partition_fixture(fixture);
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, COMMON_KEY_BYTES);

        let boot_metadata = WiiEncryptedPartitionDataReader::read_boot_metadata(&disc_bytes, partition_metadata, &decryption_keys).unwrap();
        let apploader_image =
            WiiEncryptedPartitionDataReader::read_apploader_image(&disc_bytes, partition_metadata, &decryption_keys, boot_metadata.apploader()).unwrap();

        let expected_apploader_end_offset = WII_APPLOADER_OFFSET_BYTES as usize + apploader_image.byte_count();
        assert_eq!(
            apploader_image.bytes(),
            &logical_partition_user_data_bytes[WII_APPLOADER_OFFSET_BYTES as usize..expected_apploader_end_offset]
        );
        assert_eq!(boot_metadata.main_dol_offset_bytes(), 0x9000);
        assert_eq!(boot_metadata.fst_offset_bytes(), 0xA000);
        assert_eq!(boot_metadata.apploader_code_size_bytes(), apploader_code_size_bytes as u32);
        assert_eq!(boot_metadata.apploader_trailer_size_bytes(), apploader_trailer_size_bytes as u32);
    }

    #[test]
    fn reads_the_full_logical_data_partition_image() {
        let fixture = WiiEncryptedPartitionBootMetadataFixture::new(COMMON_KEY_BYTES, TITLE_KEY_BYTES, TITLE_ID, 1).with_partition_data_size_bytes(0x10000);
        let logical_partition_user_data_bytes = fixture.build_partition_user_data_bytes();
        let (disc_bytes, partition_metadata) = build_data_partition_fixture(fixture);
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, COMMON_KEY_BYTES);

        let partition_data_image = WiiEncryptedPartitionDataReader::read_data_partition_image(&disc_bytes, partition_metadata, &decryption_keys).unwrap();

        assert_eq!(partition_data_image.byte_count(), logical_partition_user_data_bytes.len());
        assert_eq!(partition_data_image.bytes(), logical_partition_user_data_bytes);
    }

    #[test]
    fn rejects_missing_common_keys() {
        let (disc_bytes, partition_metadata) =
            build_data_partition_fixture(WiiEncryptedPartitionBootMetadataFixture::new(COMMON_KEY_BYTES, TITLE_KEY_BYTES, TITLE_ID, 2));

        let read_error = WiiEncryptedPartitionDataReader::read_boot_metadata(&disc_bytes, partition_metadata, &WiiPartitionDecryptionKeys::new()).unwrap_err();

        assert_eq!(read_error.message(), "wii encrypted partition data reader requires a common key for index 2");
    }

    #[test]
    fn rejects_truncated_encrypted_clusters() {
        let (mut disc_bytes, partition_metadata) =
            build_data_partition_fixture(WiiEncryptedPartitionBootMetadataFixture::new(COMMON_KEY_BYTES, TITLE_KEY_BYTES, TITLE_ID, 1));
        disc_bytes.truncate(partition_metadata.partition_data_absolute_offset_bytes() as usize + WII_PARTITION_DATA_CLUSTER_BYTE_COUNT - 1);
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, COMMON_KEY_BYTES);

        let read_error = WiiEncryptedPartitionDataReader::read_boot_metadata(&disc_bytes, partition_metadata, &decryption_keys).unwrap_err();

        assert_eq!(
            read_error.message(),
            format!(
                "wii encrypted partition data reader requires at least {} bytes to read encrypted cluster 0 but disc only contains {}",
                partition_metadata.partition_data_absolute_offset_bytes() as usize + WII_PARTITION_DATA_CLUSTER_BYTE_COUNT,
                partition_metadata.partition_data_absolute_offset_bytes() as usize + WII_PARTITION_DATA_CLUSTER_BYTE_COUNT - 1
            )
        );
    }

    #[test]
    fn rejects_boot_regions_that_extend_past_partition_data() {
        let (disc_bytes, partition_metadata) = build_data_partition_fixture(
            WiiEncryptedPartitionBootMetadataFixture::new(COMMON_KEY_BYTES, TITLE_KEY_BYTES, TITLE_ID, 1).with_declared_partition_data_size_bytes(0x4300),
        );
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, COMMON_KEY_BYTES);

        let read_error = WiiEncryptedPartitionDataReader::read_boot_metadata(&disc_bytes, partition_metadata, &decryption_keys).unwrap_err();

        assert_eq!(
            read_error.message(),
            "wii encrypted partition data reader fst requires 17664 bytes inside partition data but partition only declares 17152"
        );
    }

    #[test]
    fn rejects_fst_sizes_that_exceed_the_reserved_maximum() {
        let (disc_bytes, partition_metadata) = build_data_partition_fixture(
            WiiEncryptedPartitionBootMetadataFixture::new(COMMON_KEY_BYTES, TITLE_KEY_BYTES, TITLE_ID, 1)
                .with_fst_size_bytes(0x900)
                .with_fst_maximum_size_bytes(0x500),
        );
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, COMMON_KEY_BYTES);

        let read_error = WiiEncryptedPartitionDataReader::read_boot_metadata(&disc_bytes, partition_metadata, &decryption_keys).unwrap_err();

        assert_eq!(
            read_error.message(),
            "wii encrypted partition data reader fst size 2304 exceeds its reserved maximum 1280"
        );
    }
}
