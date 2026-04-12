use std::convert::TryFrom;

use common_errors::DolrusError;

const WII_PARTITION_TMD_SIZE_OFFSET: usize = 0x2A4;
const WII_PARTITION_TMD_OFFSET_OFFSET: usize = 0x2A8;
const WII_PARTITION_CERT_CHAIN_SIZE_OFFSET: usize = 0x2AC;
const WII_PARTITION_CERT_CHAIN_OFFSET_OFFSET: usize = 0x2B0;
const WII_PARTITION_H3_OFFSET_OFFSET: usize = 0x2B4;
const WII_PARTITION_DATA_OFFSET_OFFSET: usize = 0x2B8;
const WII_PARTITION_DATA_SIZE_OFFSET: usize = 0x2BC;
const WII_PARTITION_HEADER_U32_BYTE_COUNT: usize = 4;

pub const WII_PARTITION_H3_BYTE_COUNT: usize = 0x18000;
pub const WII_PARTITION_HEADER_REQUIRED_BYTE_COUNT: usize = WII_PARTITION_DATA_SIZE_OFFSET + WII_PARTITION_HEADER_U32_BYTE_COUNT;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiPartitionHeader {
    tmd_size_bytes: u32,
    tmd_offset_bytes: u64,
    cert_chain_size_bytes: u32,
    cert_chain_offset_bytes: u64,
    h3_table_offset_bytes: u64,
    data_offset_bytes: u64,
    data_size_bytes: u64,
}

impl WiiPartitionHeader {
    pub const fn new(
        tmd_size_bytes: u32,
        tmd_offset_bytes: u64,
        cert_chain_size_bytes: u32,
        cert_chain_offset_bytes: u64,
        h3_table_offset_bytes: u64,
        data_offset_bytes: u64,
        data_size_bytes: u64,
    ) -> Self {
        Self {
            tmd_size_bytes,
            tmd_offset_bytes,
            cert_chain_size_bytes,
            cert_chain_offset_bytes,
            h3_table_offset_bytes,
            data_offset_bytes,
            data_size_bytes,
        }
    }

    /// Parses the fixed-width Wii partition header for a partition selected from the disc partition table.
    pub fn parse(
        disc_bytes: &[u8],
        partition_offset_bytes: u64,
    ) -> Result<Self, DolrusError> {
        let partition_offset = usize::try_from(partition_offset_bytes).map_err(|_| {
            DolrusError::new(format!(
                "wii partition header partition offset {partition_offset_bytes} does not fit in host usize"
            ))
        })?;
        let partition_header_required_byte_count = partition_offset
            .checked_add(WII_PARTITION_HEADER_REQUIRED_BYTE_COUNT)
            .ok_or_else(|| DolrusError::new("wii partition header required byte count overflowed"))?;

        if disc_bytes.len() < partition_header_required_byte_count {
            return Err(DolrusError::new(format!(
                "wii partition header requires at least {partition_header_required_byte_count} bytes but received {}",
                disc_bytes.len()
            )));
        }

        let tmd_size_bytes = read_big_endian_u32(disc_bytes, partition_offset + WII_PARTITION_TMD_SIZE_OFFSET)?;
        let tmd_offset_bytes = read_big_endian_u32_shifted(disc_bytes, partition_offset + WII_PARTITION_TMD_OFFSET_OFFSET)?;
        let cert_chain_size_bytes = read_big_endian_u32(disc_bytes, partition_offset + WII_PARTITION_CERT_CHAIN_SIZE_OFFSET)?;
        let cert_chain_offset_bytes = read_big_endian_u32_shifted(disc_bytes, partition_offset + WII_PARTITION_CERT_CHAIN_OFFSET_OFFSET)?;
        let h3_table_offset_bytes = read_big_endian_u32_shifted(disc_bytes, partition_offset + WII_PARTITION_H3_OFFSET_OFFSET)?;
        let data_offset_bytes = read_big_endian_u32_shifted(disc_bytes, partition_offset + WII_PARTITION_DATA_OFFSET_OFFSET)?;
        let data_size_bytes = read_big_endian_u32_shifted(disc_bytes, partition_offset + WII_PARTITION_DATA_SIZE_OFFSET)?;

        validate_partition_region_within_disc(disc_bytes.len(), partition_offset_bytes, tmd_offset_bytes, u64::from(tmd_size_bytes), "tmd")?;
        validate_partition_region_within_disc(
            disc_bytes.len(),
            partition_offset_bytes,
            cert_chain_offset_bytes,
            u64::from(cert_chain_size_bytes),
            "cert chain",
        )?;
        validate_partition_region_within_disc(
            disc_bytes.len(),
            partition_offset_bytes,
            h3_table_offset_bytes,
            WII_PARTITION_H3_BYTE_COUNT as u64,
            "h3 table",
        )?;
        validate_partition_offset_within_disc(disc_bytes.len(), partition_offset_bytes, data_offset_bytes, "data")?;

        Ok(Self::new(
            tmd_size_bytes,
            tmd_offset_bytes,
            cert_chain_size_bytes,
            cert_chain_offset_bytes,
            h3_table_offset_bytes,
            data_offset_bytes,
            data_size_bytes,
        ))
    }

    pub const fn tmd_size_bytes(self) -> u32 {
        self.tmd_size_bytes
    }

    pub const fn tmd_offset_bytes(self) -> u64 {
        self.tmd_offset_bytes
    }

    pub const fn cert_chain_size_bytes(self) -> u32 {
        self.cert_chain_size_bytes
    }

    pub const fn cert_chain_offset_bytes(self) -> u64 {
        self.cert_chain_offset_bytes
    }

    pub const fn h3_table_offset_bytes(self) -> u64 {
        self.h3_table_offset_bytes
    }

    pub const fn data_offset_bytes(self) -> u64 {
        self.data_offset_bytes
    }

    pub const fn data_size_bytes(self) -> u64 {
        self.data_size_bytes
    }
}

fn read_big_endian_u32(
    disc_bytes: &[u8],
    byte_offset: usize,
) -> Result<u32, DolrusError> {
    let required_byte_count = byte_offset
        .checked_add(WII_PARTITION_HEADER_U32_BYTE_COUNT)
        .ok_or_else(|| DolrusError::new("wii partition header byte offset overflowed"))?;
    if disc_bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "wii partition header requires at least {required_byte_count} bytes but received {}",
            disc_bytes.len()
        )));
    }

    Ok(u32::from_be_bytes([
        disc_bytes[byte_offset],
        disc_bytes[byte_offset + 1],
        disc_bytes[byte_offset + 2],
        disc_bytes[byte_offset + 3],
    ]))
}

fn read_big_endian_u32_shifted(
    disc_bytes: &[u8],
    byte_offset: usize,
) -> Result<u64, DolrusError> {
    Ok(u64::from(read_big_endian_u32(disc_bytes, byte_offset)?) << 2)
}

fn validate_partition_region_within_disc(
    disc_byte_count: usize,
    partition_offset_bytes: u64,
    region_offset_bytes: u64,
    region_byte_count: u64,
    region_name: &str,
) -> Result<(), DolrusError> {
    let partition_region_start_bytes = partition_offset_bytes
        .checked_add(region_offset_bytes)
        .ok_or_else(|| DolrusError::new(format!("wii partition header {region_name} start offset overflowed")))?;
    let partition_region_required_byte_count = partition_region_start_bytes
        .checked_add(region_byte_count)
        .ok_or_else(|| DolrusError::new(format!("wii partition header {region_name} required byte count overflowed")))?;
    let partition_region_required_byte_count = usize::try_from(partition_region_required_byte_count).map_err(|_| {
        DolrusError::new(format!(
            "wii partition header {region_name} required byte count {partition_region_required_byte_count} does not fit in host usize"
        ))
    })?;

    if disc_byte_count < partition_region_required_byte_count {
        return Err(DolrusError::new(format!(
            "wii partition header {region_name} requires at least {partition_region_required_byte_count} bytes but received {disc_byte_count}"
        )));
    }

    Ok(())
}

fn validate_partition_offset_within_disc(
    disc_byte_count: usize,
    partition_offset_bytes: u64,
    region_offset_bytes: u64,
    region_name: &str,
) -> Result<(), DolrusError> {
    let partition_region_start_bytes = partition_offset_bytes
        .checked_add(region_offset_bytes)
        .ok_or_else(|| DolrusError::new(format!("wii partition header {region_name} start offset overflowed")))?;
    let partition_region_start_bytes = usize::try_from(partition_region_start_bytes).map_err(|_| {
        DolrusError::new(format!(
            "wii partition header {region_name} start offset {partition_region_start_bytes} does not fit in host usize"
        ))
    })?;

    if disc_byte_count <= partition_region_start_bytes {
        return Err(DolrusError::new(format!(
            "wii partition header {region_name} starts at byte {partition_region_start_bytes} but disc only contains {disc_byte_count} bytes"
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{WII_PARTITION_H3_BYTE_COUNT, WII_PARTITION_HEADER_REQUIRED_BYTE_COUNT, WiiPartitionHeader};

    #[test]
    fn parses_partition_header_fields() {
        let partition_offset = 0x50000usize;
        let mut disc_bytes = vec![0u8; 0x70001];

        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2A4, 0x100);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2A8, 0x2C0 >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2AC, 0x80);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B0, 0x400 >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B4, 0x1000 >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B8, 0x20000 >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2BC, 0x40000 >> 2);

        let partition_header = WiiPartitionHeader::parse(&disc_bytes, partition_offset as u64).unwrap();

        assert_eq!(partition_header.tmd_size_bytes(), 0x100);
        assert_eq!(partition_header.tmd_offset_bytes(), 0x2C0);
        assert_eq!(partition_header.cert_chain_size_bytes(), 0x80);
        assert_eq!(partition_header.cert_chain_offset_bytes(), 0x400);
        assert_eq!(partition_header.h3_table_offset_bytes(), 0x1000);
        assert_eq!(partition_header.data_offset_bytes(), 0x20000);
        assert_eq!(partition_header.data_size_bytes(), 0x40000);
    }

    #[test]
    fn rejects_truncated_partition_headers() {
        let partition_offset = 0x50000usize;
        let parse_error = WiiPartitionHeader::parse(
            &vec![0u8; partition_offset + WII_PARTITION_HEADER_REQUIRED_BYTE_COUNT - 1],
            partition_offset as u64,
        )
        .unwrap_err();

        assert_eq!(parse_error.message(), "wii partition header requires at least 328384 bytes but received 328383");
    }

    #[test]
    fn rejects_tmd_regions_that_extend_past_the_disc_bytes() {
        let partition_offset = 0x50000usize;
        let mut disc_bytes = vec![0u8; partition_offset + WII_PARTITION_HEADER_REQUIRED_BYTE_COUNT];

        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2A4, 0x100);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2A8, 0x2C0 >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2AC, 0);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B0, 0);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B4, 0x1000 >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B8, 0x20000 >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2BC, 0x40000 >> 2);

        let parse_error = WiiPartitionHeader::parse(&disc_bytes, partition_offset as u64).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "wii partition header tmd requires at least 328640 bytes but received 328384"
        );
    }

    #[test]
    fn rejects_h3_tables_that_extend_past_the_disc_bytes() {
        let partition_offset = 0x50000usize;
        let mut disc_bytes = vec![0u8; partition_offset + WII_PARTITION_HEADER_REQUIRED_BYTE_COUNT + 0x1000];

        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2A4, 0);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2A8, 0);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2AC, 0);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B0, 0);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B4, 0x1000 >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B8, 0x20000 >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2BC, 0x40000 >> 2);

        let parse_error = WiiPartitionHeader::parse(&disc_bytes, partition_offset as u64).unwrap_err();

        assert_eq!(
            parse_error.message(),
            format!(
                "wii partition header h3 table requires at least {} bytes but received {}",
                partition_offset + 0x1000 + WII_PARTITION_H3_BYTE_COUNT,
                partition_offset + WII_PARTITION_HEADER_REQUIRED_BYTE_COUNT + 0x1000
            )
        );
    }
    #[test]
    fn rejects_data_offsets_that_do_not_point_into_the_disc() {
        let partition_offset = 0x50000usize;
        let mut disc_bytes = vec![0u8; partition_offset + WII_PARTITION_H3_BYTE_COUNT + 0x1000];

        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2A4, 0);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2A8, 0);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2AC, 0);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B0, 0);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B4, 0x1000 >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2B8, 0x20000 >> 2);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x2BC, 0x40000 >> 2);

        let parse_error = WiiPartitionHeader::parse(&disc_bytes, partition_offset as u64).unwrap_err();

        assert_eq!(
            parse_error.message(),
            format!(
                "wii partition header data starts at byte {} but disc only contains {} bytes",
                partition_offset + 0x20000,
                partition_offset + WII_PARTITION_H3_BYTE_COUNT + 0x1000
            )
        );
    }

    fn write_big_endian_u32(
        disc_bytes: &mut [u8],
        byte_offset: usize,
        value: u32,
    ) {
        disc_bytes[byte_offset..byte_offset + 4].copy_from_slice(&value.to_be_bytes());
    }
}
