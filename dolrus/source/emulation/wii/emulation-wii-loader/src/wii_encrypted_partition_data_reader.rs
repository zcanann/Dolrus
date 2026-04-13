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
    use aes::cipher::{BlockEncrypt, KeyInit};
    use emulation_common_disc::{WiiPartitionHeader, WiiPartitionKind, WiiPartitionTableEntry};

    use super::{
        WII_AES_BLOCK_BYTE_COUNT, WII_APPLOADER_BUILD_DATE_BYTE_COUNT, WII_APPLOADER_BUILD_DATE_OFFSET, WII_APPLOADER_CODE_SIZE_OFFSET,
        WII_APPLOADER_ENTRY_POINT_OFFSET, WII_APPLOADER_HEADER_BYTE_COUNT, WII_APPLOADER_OFFSET_BYTES, WII_APPLOADER_TRAILER_SIZE_OFFSET,
        WII_BOOT_HEADER_FST_MAXIMUM_SIZE_OFFSET, WII_BOOT_HEADER_FST_OFFSET_OFFSET, WII_BOOT_HEADER_FST_SIZE_OFFSET, WII_BOOT_HEADER_MAIN_DOL_OFFSET_OFFSET,
        WII_PARTITION_DATA_CLUSTER_BYTE_COUNT, WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT, WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT,
        WII_PARTITION_DATA_CLUSTER_USER_DATA_IV_OFFSET, WiiEncryptedPartitionDataReader, aes128_cbc_decrypt_no_padding, read_fixed_byte_array,
    };
    use crate::{WiiDataPartitionLoadMetadata, WiiPartitionDecryptionKeys, WiiPartitionTicket};

    #[test]
    fn decrypts_first_cluster_and_extracts_boot_metadata() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let partition_metadata = build_partition_metadata(0x40000, encrypt_title_key(&common_key_bytes, title_id, &title_key_bytes), title_id, 1);
        let mut disc_bytes = vec![0u8; partition_metadata.partition_data_absolute_offset_bytes() as usize + WII_PARTITION_DATA_CLUSTER_BYTE_COUNT];
        let cluster_plaintext_iv_bytes = [
            0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A, 0x8B, 0x8C, 0x8D, 0x8E, 0x8F,
        ];
        let encrypted_cluster_bytes = build_encrypted_cluster(&title_key_bytes, cluster_plaintext_iv_bytes);
        let cluster_offset = partition_metadata.partition_data_absolute_offset_bytes() as usize;
        disc_bytes[cluster_offset..cluster_offset + WII_PARTITION_DATA_CLUSTER_BYTE_COUNT].copy_from_slice(&encrypted_cluster_bytes);
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes);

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
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let apploader_code_size_bytes = 0x5800;
        let apploader_trailer_size_bytes = 0x80;
        let logical_partition_user_data_bytes =
            build_partition_user_data_bytes(0x10000, 0x9000, 0xA000, 0x500, 0x900, apploader_code_size_bytes, apploader_trailer_size_bytes);
        let encrypted_partition_data_bytes = build_encrypted_partition_data_bytes(&title_key_bytes, &logical_partition_user_data_bytes);
        let partition_metadata = build_partition_metadata(
            logical_partition_user_data_bytes.len() as u64,
            encrypt_title_key(&common_key_bytes, title_id, &title_key_bytes),
            title_id,
            1,
        );
        let mut disc_bytes = vec![0u8; partition_metadata.partition_data_absolute_offset_bytes() as usize + encrypted_partition_data_bytes.len()];
        let cluster_offset = partition_metadata.partition_data_absolute_offset_bytes() as usize;
        disc_bytes[cluster_offset..cluster_offset + encrypted_partition_data_bytes.len()].copy_from_slice(&encrypted_partition_data_bytes);
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes);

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
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let logical_partition_user_data_bytes = build_partition_user_data_bytes(0x10000, 0x3000, 0x4000, 0x500, 0x900, 0x1800, 0x80);
        let encrypted_partition_data_bytes = build_encrypted_partition_data_bytes(&title_key_bytes, &logical_partition_user_data_bytes);
        let partition_metadata = build_partition_metadata(
            logical_partition_user_data_bytes.len() as u64,
            encrypt_title_key(&common_key_bytes, title_id, &title_key_bytes),
            title_id,
            1,
        );
        let mut disc_bytes = vec![0u8; partition_metadata.partition_data_absolute_offset_bytes() as usize + encrypted_partition_data_bytes.len()];
        let cluster_offset = partition_metadata.partition_data_absolute_offset_bytes() as usize;
        disc_bytes[cluster_offset..cluster_offset + encrypted_partition_data_bytes.len()].copy_from_slice(&encrypted_partition_data_bytes);
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes);

        let partition_data_image = WiiEncryptedPartitionDataReader::read_data_partition_image(&disc_bytes, partition_metadata, &decryption_keys).unwrap();

        assert_eq!(partition_data_image.byte_count(), logical_partition_user_data_bytes.len());
        assert_eq!(partition_data_image.bytes(), logical_partition_user_data_bytes);
    }

    #[test]
    fn rejects_missing_common_keys() {
        let title_id = 0x0001_0000_524D_4745;
        let partition_metadata = build_partition_metadata(0x40000, [0x11; 16], title_id, 2);
        let disc_bytes = vec![0u8; partition_metadata.partition_data_absolute_offset_bytes() as usize + WII_PARTITION_DATA_CLUSTER_BYTE_COUNT];

        let read_error = WiiEncryptedPartitionDataReader::read_boot_metadata(&disc_bytes, partition_metadata, &WiiPartitionDecryptionKeys::new()).unwrap_err();

        assert_eq!(read_error.message(), "wii encrypted partition data reader requires a common key for index 2");
    }

    #[test]
    fn rejects_truncated_encrypted_clusters() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let partition_metadata = build_partition_metadata(0x40000, encrypt_title_key(&common_key_bytes, title_id, &title_key_bytes), title_id, 1);
        let disc_bytes = vec![0u8; partition_metadata.partition_data_absolute_offset_bytes() as usize + WII_PARTITION_DATA_CLUSTER_BYTE_COUNT - 1];
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes);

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
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let partition_metadata = build_partition_metadata(0x4300, encrypt_title_key(&common_key_bytes, title_id, &title_key_bytes), title_id, 1);
        let mut disc_bytes = vec![0u8; partition_metadata.partition_data_absolute_offset_bytes() as usize + WII_PARTITION_DATA_CLUSTER_BYTE_COUNT];
        let encrypted_cluster_bytes = build_encrypted_cluster(&title_key_bytes, [0x90; 16]);
        let cluster_offset = partition_metadata.partition_data_absolute_offset_bytes() as usize;
        disc_bytes[cluster_offset..cluster_offset + WII_PARTITION_DATA_CLUSTER_BYTE_COUNT].copy_from_slice(&encrypted_cluster_bytes);
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes);

        let read_error = WiiEncryptedPartitionDataReader::read_boot_metadata(&disc_bytes, partition_metadata, &decryption_keys).unwrap_err();

        assert_eq!(
            read_error.message(),
            "wii encrypted partition data reader fst requires 17664 bytes inside partition data but partition only declares 17152"
        );
    }

    #[test]
    fn rejects_fst_sizes_that_exceed_the_reserved_maximum() {
        let common_key_bytes = [0x42; 16];
        let title_key_bytes = [0x24; 16];
        let title_id = 0x0001_0000_524D_4745;
        let partition_metadata = build_partition_metadata(0x40000, encrypt_title_key(&common_key_bytes, title_id, &title_key_bytes), title_id, 1);
        let mut disc_bytes = vec![0u8; partition_metadata.partition_data_absolute_offset_bytes() as usize + WII_PARTITION_DATA_CLUSTER_BYTE_COUNT];
        let mut encrypted_cluster_bytes = build_encrypted_cluster(&title_key_bytes, [0x90; 16]);
        let decrypted_cluster_hash_bytes = aes128_cbc_decrypt_no_padding(
            &title_key_bytes,
            &[0; WII_AES_BLOCK_BYTE_COUNT],
            &encrypted_cluster_bytes[..WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT],
        )
        .unwrap();
        let cluster_user_data_iv_bytes = read_fixed_byte_array(
            &decrypted_cluster_hash_bytes,
            WII_PARTITION_DATA_CLUSTER_USER_DATA_IV_OFFSET,
            "cluster user-data iv",
        )
        .unwrap();
        let mut decrypted_cluster_user_data_bytes = aes128_cbc_decrypt_no_padding(
            &title_key_bytes,
            &cluster_user_data_iv_bytes,
            &encrypted_cluster_bytes
                [WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT..WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT + WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT],
        )
        .unwrap();
        write_big_endian_u32(&mut decrypted_cluster_user_data_bytes, WII_BOOT_HEADER_FST_SIZE_OFFSET, 0x900);
        write_big_endian_u32(&mut decrypted_cluster_user_data_bytes, WII_BOOT_HEADER_FST_MAXIMUM_SIZE_OFFSET, 0x500);
        encrypted_cluster_bytes[..WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT].copy_from_slice(&aes128_cbc_encrypt_no_padding(
            &title_key_bytes,
            &[0; WII_AES_BLOCK_BYTE_COUNT],
            &decrypted_cluster_hash_bytes,
        ));
        encrypted_cluster_bytes[WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT..WII_PARTITION_DATA_CLUSTER_BYTE_COUNT].copy_from_slice(
            &aes128_cbc_encrypt_no_padding(&title_key_bytes, &cluster_user_data_iv_bytes, &decrypted_cluster_user_data_bytes),
        );
        let cluster_offset = partition_metadata.partition_data_absolute_offset_bytes() as usize;
        disc_bytes[cluster_offset..cluster_offset + WII_PARTITION_DATA_CLUSTER_BYTE_COUNT].copy_from_slice(&encrypted_cluster_bytes);
        let decryption_keys = WiiPartitionDecryptionKeys::new().with_common_key(1, common_key_bytes);

        let read_error = WiiEncryptedPartitionDataReader::read_boot_metadata(&disc_bytes, partition_metadata, &decryption_keys).unwrap_err();

        assert_eq!(
            read_error.message(),
            "wii encrypted partition data reader fst size 2304 exceeds its reserved maximum 1280"
        );
    }

    fn build_partition_metadata(
        partition_data_size_bytes: u64,
        encrypted_title_key_bytes: [u8; 16],
        title_id: u64,
        common_key_index: u8,
    ) -> WiiDataPartitionLoadMetadata {
        let partition_offset_bytes = 0x50000;
        let partition_header = WiiPartitionHeader::new(0x100, 0x2C0, 0x80, 0x400, 0x1000, 0x20000, partition_data_size_bytes);
        let partition_ticket = WiiPartitionTicket::new(encrypted_title_key_bytes, title_id, common_key_index);

        WiiDataPartitionLoadMetadata::from_partition_table_entry_and_header(
            WiiPartitionTableEntry::new(0, 0, 0x40020, partition_offset_bytes, WiiPartitionKind::Data),
            partition_ticket,
            partition_header,
        )
    }

    fn build_encrypted_cluster(
        title_key_bytes: &[u8; 16],
        cluster_user_data_iv_bytes: [u8; 16],
    ) -> Vec<u8> {
        let mut cluster_hash_plaintext_bytes = vec![0u8; WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT];
        cluster_hash_plaintext_bytes[WII_PARTITION_DATA_CLUSTER_USER_DATA_IV_OFFSET..WII_PARTITION_DATA_CLUSTER_USER_DATA_IV_OFFSET + WII_AES_BLOCK_BYTE_COUNT]
            .copy_from_slice(&cluster_user_data_iv_bytes);

        let mut cluster_user_data_plaintext_bytes = vec![0u8; WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT];
        write_big_endian_u32(&mut cluster_user_data_plaintext_bytes, WII_BOOT_HEADER_MAIN_DOL_OFFSET_OFFSET, 0x3000);
        write_big_endian_u32(&mut cluster_user_data_plaintext_bytes, WII_BOOT_HEADER_FST_OFFSET_OFFSET, 0x4000);
        write_big_endian_u32(&mut cluster_user_data_plaintext_bytes, WII_BOOT_HEADER_FST_SIZE_OFFSET, 0x500);
        write_big_endian_u32(&mut cluster_user_data_plaintext_bytes, WII_BOOT_HEADER_FST_MAXIMUM_SIZE_OFFSET, 0x900);
        cluster_user_data_plaintext_bytes[WII_APPLOADER_BUILD_DATE_OFFSET..WII_APPLOADER_BUILD_DATE_OFFSET + WII_APPLOADER_BUILD_DATE_BYTE_COUNT]
            .copy_from_slice(&[
                b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
            ]);
        write_big_endian_u32(&mut cluster_user_data_plaintext_bytes, WII_APPLOADER_ENTRY_POINT_OFFSET, 0x8120_0000);
        write_big_endian_u32(&mut cluster_user_data_plaintext_bytes, WII_APPLOADER_CODE_SIZE_OFFSET, 0x1800);
        write_big_endian_u32(&mut cluster_user_data_plaintext_bytes, WII_APPLOADER_TRAILER_SIZE_OFFSET, 0x80);
        write_synthetic_apploader_body_bytes(
            &mut cluster_user_data_plaintext_bytes,
            WII_APPLOADER_OFFSET_BYTES as usize + WII_APPLOADER_HEADER_BYTE_COUNT as usize,
            0x1800,
            0x80,
        );

        let mut encrypted_cluster_bytes = Vec::with_capacity(WII_PARTITION_DATA_CLUSTER_BYTE_COUNT);
        encrypted_cluster_bytes.extend_from_slice(&aes128_cbc_encrypt_no_padding(
            title_key_bytes,
            &[0; WII_AES_BLOCK_BYTE_COUNT],
            &cluster_hash_plaintext_bytes,
        ));
        encrypted_cluster_bytes.extend_from_slice(&aes128_cbc_encrypt_no_padding(
            title_key_bytes,
            &cluster_user_data_iv_bytes,
            &cluster_user_data_plaintext_bytes,
        ));
        encrypted_cluster_bytes
    }

    fn build_partition_user_data_bytes(
        partition_user_data_byte_count: usize,
        main_dol_offset_bytes: u32,
        fst_offset_bytes: u32,
        fst_size_bytes: u32,
        fst_maximum_size_bytes: u32,
        apploader_code_size_bytes: usize,
        apploader_trailer_size_bytes: usize,
    ) -> Vec<u8> {
        let apploader_total_byte_count = WII_APPLOADER_HEADER_BYTE_COUNT as usize + apploader_code_size_bytes + apploader_trailer_size_bytes;
        let required_partition_user_data_byte_count = partition_user_data_byte_count.max(WII_APPLOADER_OFFSET_BYTES as usize + apploader_total_byte_count);
        let mut partition_user_data_bytes = vec![0u8; required_partition_user_data_byte_count];
        write_big_endian_u32(&mut partition_user_data_bytes, WII_BOOT_HEADER_MAIN_DOL_OFFSET_OFFSET, main_dol_offset_bytes);
        write_big_endian_u32(&mut partition_user_data_bytes, WII_BOOT_HEADER_FST_OFFSET_OFFSET, fst_offset_bytes);
        write_big_endian_u32(&mut partition_user_data_bytes, WII_BOOT_HEADER_FST_SIZE_OFFSET, fst_size_bytes);
        write_big_endian_u32(&mut partition_user_data_bytes, WII_BOOT_HEADER_FST_MAXIMUM_SIZE_OFFSET, fst_maximum_size_bytes);
        partition_user_data_bytes[WII_APPLOADER_BUILD_DATE_OFFSET..WII_APPLOADER_BUILD_DATE_OFFSET + WII_APPLOADER_BUILD_DATE_BYTE_COUNT].copy_from_slice(&[
            b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
        ]);
        write_big_endian_u32(&mut partition_user_data_bytes, WII_APPLOADER_ENTRY_POINT_OFFSET, 0x8120_0000);
        write_big_endian_u32(&mut partition_user_data_bytes, WII_APPLOADER_CODE_SIZE_OFFSET, apploader_code_size_bytes as u32);
        write_big_endian_u32(
            &mut partition_user_data_bytes,
            WII_APPLOADER_TRAILER_SIZE_OFFSET,
            apploader_trailer_size_bytes as u32,
        );
        write_synthetic_apploader_body_bytes(
            &mut partition_user_data_bytes,
            WII_APPLOADER_OFFSET_BYTES as usize + WII_APPLOADER_HEADER_BYTE_COUNT as usize,
            apploader_code_size_bytes,
            apploader_trailer_size_bytes,
        );

        partition_user_data_bytes
    }

    fn build_encrypted_partition_data_bytes(
        title_key_bytes: &[u8; 16],
        logical_partition_user_data_bytes: &[u8],
    ) -> Vec<u8> {
        let cluster_count = logical_partition_user_data_bytes
            .len()
            .div_ceil(WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT);
        let mut encrypted_partition_data_bytes = Vec::with_capacity(cluster_count * WII_PARTITION_DATA_CLUSTER_BYTE_COUNT);

        for cluster_index in 0..cluster_count {
            let cluster_user_data_start_offset = cluster_index * WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT;
            let cluster_user_data_end_offset =
                (cluster_user_data_start_offset + WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT).min(logical_partition_user_data_bytes.len());
            let mut cluster_user_data_plaintext_bytes = vec![0u8; WII_PARTITION_DATA_CLUSTER_USER_DATA_BYTE_COUNT];
            cluster_user_data_plaintext_bytes[..cluster_user_data_end_offset - cluster_user_data_start_offset]
                .copy_from_slice(&logical_partition_user_data_bytes[cluster_user_data_start_offset..cluster_user_data_end_offset]);
            let cluster_user_data_iv_bytes = [
                0x80u8.wrapping_add(cluster_index as u8),
                0x81u8.wrapping_add(cluster_index as u8),
                0x82u8.wrapping_add(cluster_index as u8),
                0x83u8.wrapping_add(cluster_index as u8),
                0x84u8.wrapping_add(cluster_index as u8),
                0x85u8.wrapping_add(cluster_index as u8),
                0x86u8.wrapping_add(cluster_index as u8),
                0x87u8.wrapping_add(cluster_index as u8),
                0x88u8.wrapping_add(cluster_index as u8),
                0x89u8.wrapping_add(cluster_index as u8),
                0x8Au8.wrapping_add(cluster_index as u8),
                0x8Bu8.wrapping_add(cluster_index as u8),
                0x8Cu8.wrapping_add(cluster_index as u8),
                0x8Du8.wrapping_add(cluster_index as u8),
                0x8Eu8.wrapping_add(cluster_index as u8),
                0x8Fu8.wrapping_add(cluster_index as u8),
            ];
            let mut cluster_hash_plaintext_bytes = vec![0u8; WII_PARTITION_DATA_CLUSTER_HASH_BYTE_COUNT];
            cluster_hash_plaintext_bytes
                [WII_PARTITION_DATA_CLUSTER_USER_DATA_IV_OFFSET..WII_PARTITION_DATA_CLUSTER_USER_DATA_IV_OFFSET + WII_AES_BLOCK_BYTE_COUNT]
                .copy_from_slice(&cluster_user_data_iv_bytes);
            encrypted_partition_data_bytes.extend_from_slice(&aes128_cbc_encrypt_no_padding(
                title_key_bytes,
                &[0; WII_AES_BLOCK_BYTE_COUNT],
                &cluster_hash_plaintext_bytes,
            ));
            encrypted_partition_data_bytes.extend_from_slice(&aes128_cbc_encrypt_no_padding(
                title_key_bytes,
                &cluster_user_data_iv_bytes,
                &cluster_user_data_plaintext_bytes,
            ));
        }

        encrypted_partition_data_bytes
    }

    fn encrypt_title_key(
        common_key_bytes: &[u8; 16],
        title_id: u64,
        title_key_bytes: &[u8; 16],
    ) -> [u8; 16] {
        let mut title_key_initialization_vector_bytes = [0u8; 16];
        title_key_initialization_vector_bytes[..8].copy_from_slice(&title_id.to_be_bytes());

        let encrypted_title_key_bytes = aes128_cbc_encrypt_no_padding(common_key_bytes, &title_key_initialization_vector_bytes, title_key_bytes);
        let mut fixed_encrypted_title_key_bytes = [0u8; 16];
        fixed_encrypted_title_key_bytes.copy_from_slice(&encrypted_title_key_bytes);
        fixed_encrypted_title_key_bytes
    }

    fn aes128_cbc_encrypt_no_padding(
        key_bytes: &[u8; 16],
        initialization_vector_bytes: &[u8; 16],
        plaintext_bytes: &[u8],
    ) -> Vec<u8> {
        let cipher = aes::Aes128::new(aes::cipher::generic_array::GenericArray::from_slice(key_bytes));
        let mut previous_ciphertext_block_bytes = *initialization_vector_bytes;
        let mut encrypted_bytes = vec![0u8; plaintext_bytes.len()];

        for (block_index, plaintext_block_bytes) in plaintext_bytes
            .chunks_exact(WII_AES_BLOCK_BYTE_COUNT)
            .enumerate()
        {
            let encrypted_block_offset = block_index * WII_AES_BLOCK_BYTE_COUNT;
            let mut xored_block_bytes = [0u8; WII_AES_BLOCK_BYTE_COUNT];
            for byte_index in 0..WII_AES_BLOCK_BYTE_COUNT {
                xored_block_bytes[byte_index] = plaintext_block_bytes[byte_index] ^ previous_ciphertext_block_bytes[byte_index];
            }

            let mut encrypted_block = aes::cipher::generic_array::GenericArray::clone_from_slice(&xored_block_bytes);
            cipher.encrypt_block(&mut encrypted_block);
            encrypted_bytes[encrypted_block_offset..encrypted_block_offset + WII_AES_BLOCK_BYTE_COUNT].copy_from_slice(&encrypted_block);
            previous_ciphertext_block_bytes.copy_from_slice(&encrypted_block);
        }

        encrypted_bytes
    }

    fn write_big_endian_u32(
        bytes: &mut [u8],
        byte_offset: usize,
        value: u32,
    ) {
        bytes[byte_offset..byte_offset + 4].copy_from_slice(&value.to_be_bytes());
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
}
