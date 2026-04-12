use std::convert::TryFrom;

use common_errors::DolrusError;

const WII_PARTITION_TICKET_SIGNATURE_TYPE_OFFSET: usize = 0x000;
const WII_PARTITION_TICKET_FORMAT_VERSION_OFFSET: usize = 0x1BC;
const WII_PARTITION_TICKET_ENCRYPTED_TITLE_KEY_OFFSET: usize = 0x1BF;
const WII_PARTITION_TICKET_TICKET_ID_OFFSET: usize = 0x1D0;
const WII_PARTITION_TICKET_CONSOLE_ID_OFFSET: usize = 0x1D8;
const WII_PARTITION_TICKET_TITLE_ID_OFFSET: usize = 0x1DC;
const WII_PARTITION_TICKET_TITLE_VERSION_OFFSET: usize = 0x1E6;
const WII_PARTITION_TICKET_COMMON_KEY_INDEX_OFFSET: usize = 0x1F1;
const WII_PARTITION_TICKET_SIGNATURE_TYPE_RSA_2048: u32 = 0x0001_0001;
const WII_PARTITION_TICKET_U16_BYTE_COUNT: usize = 2;
const WII_PARTITION_TICKET_U32_BYTE_COUNT: usize = 4;
const WII_PARTITION_TICKET_U64_BYTE_COUNT: usize = 8;
const WII_PARTITION_TICKET_ENCRYPTED_TITLE_KEY_BYTE_COUNT: usize = 16;

pub const WII_PARTITION_TICKET_BYTE_COUNT: usize = 0x2A4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiPartitionTicket {
    format_version: u8,
    encrypted_title_key_bytes: [u8; WII_PARTITION_TICKET_ENCRYPTED_TITLE_KEY_BYTE_COUNT],
    ticket_id: u64,
    console_id: u32,
    title_id: u64,
    title_version: u16,
    common_key_index: u8,
}

impl WiiPartitionTicket {
    pub const fn new(
        format_version: u8,
        encrypted_title_key_bytes: [u8; WII_PARTITION_TICKET_ENCRYPTED_TITLE_KEY_BYTE_COUNT],
        ticket_id: u64,
        console_id: u32,
        title_id: u64,
        title_version: u16,
        common_key_index: u8,
    ) -> Self {
        Self {
            format_version,
            encrypted_title_key_bytes,
            ticket_id,
            console_id,
            title_id,
            title_version,
            common_key_index,
        }
    }

    /// Parses the fixed-width Wii partition ticket carried at the start of every disc partition.
    pub fn parse(
        disc_bytes: &[u8],
        partition_offset_bytes: u64,
    ) -> Result<Self, DolrusError> {
        let partition_offset = usize::try_from(partition_offset_bytes).map_err(|_| {
            DolrusError::new(format!(
                "wii partition ticket partition offset {partition_offset_bytes} does not fit in host usize"
            ))
        })?;
        let partition_ticket_required_byte_count = partition_offset
            .checked_add(WII_PARTITION_TICKET_BYTE_COUNT)
            .ok_or_else(|| DolrusError::new("wii partition ticket required byte count overflowed"))?;

        if disc_bytes.len() < partition_ticket_required_byte_count {
            return Err(DolrusError::new(format!(
                "wii partition ticket requires at least {partition_ticket_required_byte_count} bytes but received {}",
                disc_bytes.len()
            )));
        }

        let signature_type = read_big_endian_u32(disc_bytes, partition_offset + WII_PARTITION_TICKET_SIGNATURE_TYPE_OFFSET)?;
        if signature_type != WII_PARTITION_TICKET_SIGNATURE_TYPE_RSA_2048 {
            return Err(DolrusError::new(format!(
                "wii partition ticket requires RSA-2048 signature type 0x{WII_PARTITION_TICKET_SIGNATURE_TYPE_RSA_2048:08X} but received 0x{signature_type:08X}"
            )));
        }

        Ok(Self::new(
            disc_bytes[partition_offset + WII_PARTITION_TICKET_FORMAT_VERSION_OFFSET],
            read_fixed_byte_array(
                disc_bytes,
                partition_offset + WII_PARTITION_TICKET_ENCRYPTED_TITLE_KEY_OFFSET,
                "encrypted title key",
            )?,
            read_big_endian_u64(disc_bytes, partition_offset + WII_PARTITION_TICKET_TICKET_ID_OFFSET)?,
            read_big_endian_u32(disc_bytes, partition_offset + WII_PARTITION_TICKET_CONSOLE_ID_OFFSET)?,
            read_big_endian_u64(disc_bytes, partition_offset + WII_PARTITION_TICKET_TITLE_ID_OFFSET)?,
            read_big_endian_u16(disc_bytes, partition_offset + WII_PARTITION_TICKET_TITLE_VERSION_OFFSET)?,
            disc_bytes[partition_offset + WII_PARTITION_TICKET_COMMON_KEY_INDEX_OFFSET],
        ))
    }

    pub const fn format_version(self) -> u8 {
        self.format_version
    }

    pub const fn encrypted_title_key_bytes(self) -> [u8; WII_PARTITION_TICKET_ENCRYPTED_TITLE_KEY_BYTE_COUNT] {
        self.encrypted_title_key_bytes
    }

    pub const fn ticket_id(self) -> u64 {
        self.ticket_id
    }

    pub const fn console_id(self) -> u32 {
        self.console_id
    }

    pub const fn title_id(self) -> u64 {
        self.title_id
    }

    pub const fn title_version(self) -> u16 {
        self.title_version
    }

    pub const fn common_key_index(self) -> u8 {
        self.common_key_index
    }

    pub const fn title_key_initialization_vector_bytes(self) -> [u8; WII_PARTITION_TICKET_ENCRYPTED_TITLE_KEY_BYTE_COUNT] {
        let title_id_bytes = self.title_id.to_be_bytes();
        [
            title_id_bytes[0],
            title_id_bytes[1],
            title_id_bytes[2],
            title_id_bytes[3],
            title_id_bytes[4],
            title_id_bytes[5],
            title_id_bytes[6],
            title_id_bytes[7],
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ]
    }
}

fn read_big_endian_u16(
    disc_bytes: &[u8],
    byte_offset: usize,
) -> Result<u16, DolrusError> {
    let required_byte_count = byte_offset
        .checked_add(WII_PARTITION_TICKET_U16_BYTE_COUNT)
        .ok_or_else(|| DolrusError::new("wii partition ticket byte offset overflowed"))?;
    if disc_bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "wii partition ticket requires at least {required_byte_count} bytes but received {}",
            disc_bytes.len()
        )));
    }

    Ok(u16::from_be_bytes([disc_bytes[byte_offset], disc_bytes[byte_offset + 1]]))
}

fn read_big_endian_u32(
    disc_bytes: &[u8],
    byte_offset: usize,
) -> Result<u32, DolrusError> {
    let required_byte_count = byte_offset
        .checked_add(WII_PARTITION_TICKET_U32_BYTE_COUNT)
        .ok_or_else(|| DolrusError::new("wii partition ticket byte offset overflowed"))?;
    if disc_bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "wii partition ticket requires at least {required_byte_count} bytes but received {}",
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

fn read_big_endian_u64(
    disc_bytes: &[u8],
    byte_offset: usize,
) -> Result<u64, DolrusError> {
    let required_byte_count = byte_offset
        .checked_add(WII_PARTITION_TICKET_U64_BYTE_COUNT)
        .ok_or_else(|| DolrusError::new("wii partition ticket byte offset overflowed"))?;
    if disc_bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "wii partition ticket requires at least {required_byte_count} bytes but received {}",
            disc_bytes.len()
        )));
    }

    Ok(u64::from_be_bytes([
        disc_bytes[byte_offset],
        disc_bytes[byte_offset + 1],
        disc_bytes[byte_offset + 2],
        disc_bytes[byte_offset + 3],
        disc_bytes[byte_offset + 4],
        disc_bytes[byte_offset + 5],
        disc_bytes[byte_offset + 6],
        disc_bytes[byte_offset + 7],
    ]))
}

fn read_fixed_byte_array<const BYTE_COUNT: usize>(
    disc_bytes: &[u8],
    byte_offset: usize,
    field_name: &str,
) -> Result<[u8; BYTE_COUNT], DolrusError> {
    let required_byte_count = byte_offset
        .checked_add(BYTE_COUNT)
        .ok_or_else(|| DolrusError::new(format!("wii partition ticket {field_name} byte offset overflowed")))?;
    if disc_bytes.len() < required_byte_count {
        return Err(DolrusError::new(format!(
            "wii partition ticket {field_name} requires at least {required_byte_count} bytes but received {}",
            disc_bytes.len()
        )));
    }

    let mut bytes = [0u8; BYTE_COUNT];
    bytes.copy_from_slice(&disc_bytes[byte_offset..required_byte_count]);
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::{WII_PARTITION_TICKET_BYTE_COUNT, WiiPartitionTicket};

    #[test]
    fn parses_partition_ticket_fields() {
        let partition_offset = 0x50000usize;
        let mut disc_bytes = vec![0u8; partition_offset + WII_PARTITION_TICKET_BYTE_COUNT];

        write_big_endian_u32(&mut disc_bytes, partition_offset, 0x0001_0001);
        disc_bytes[partition_offset + 0x1BC] = 0;
        disc_bytes[partition_offset + 0x1BF..partition_offset + 0x1CF].copy_from_slice(&[
            0x10, 0x32, 0x54, 0x76, 0x98, 0xBA, 0xDC, 0xFE, 0x55, 0x44, 0x33, 0x22, 0x11, 0xAA, 0xBB, 0xCC,
        ]);
        write_big_endian_u64(&mut disc_bytes, partition_offset + 0x1D0, 0x0123_4567_89AB_CDEF);
        write_big_endian_u32(&mut disc_bytes, partition_offset + 0x1D8, 0x89AB_CDEF);
        write_big_endian_u64(&mut disc_bytes, partition_offset + 0x1DC, 0x0001_0000_524D_4745);
        write_big_endian_u16(&mut disc_bytes, partition_offset + 0x1E6, 3);
        disc_bytes[partition_offset + 0x1F1] = 1;

        let partition_ticket = WiiPartitionTicket::parse(&disc_bytes, partition_offset as u64).unwrap();

        assert_eq!(partition_ticket.format_version(), 0);
        assert_eq!(
            partition_ticket.encrypted_title_key_bytes(),
            [
                0x10, 0x32, 0x54, 0x76, 0x98, 0xBA, 0xDC, 0xFE, 0x55, 0x44, 0x33, 0x22, 0x11, 0xAA, 0xBB, 0xCC
            ]
        );
        assert_eq!(partition_ticket.ticket_id(), 0x0123_4567_89AB_CDEF);
        assert_eq!(partition_ticket.console_id(), 0x89AB_CDEF);
        assert_eq!(partition_ticket.title_id(), 0x0001_0000_524D_4745);
        assert_eq!(partition_ticket.title_version(), 3);
        assert_eq!(partition_ticket.common_key_index(), 1);
        assert_eq!(
            partition_ticket.title_key_initialization_vector_bytes(),
            [
                0x00, 0x01, 0x00, 0x00, 0x52, 0x4D, 0x47, 0x45, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
    }

    #[test]
    fn rejects_truncated_partition_tickets() {
        let partition_offset = 0x50000usize;
        let parse_error = WiiPartitionTicket::parse(&vec![0u8; partition_offset + WII_PARTITION_TICKET_BYTE_COUNT - 1], partition_offset as u64).unwrap_err();

        assert_eq!(parse_error.message(), "wii partition ticket requires at least 328356 bytes but received 328355");
    }

    #[test]
    fn rejects_partition_tickets_with_unsupported_signature_types() {
        let partition_offset = 0x50000usize;
        let mut disc_bytes = vec![0u8; partition_offset + WII_PARTITION_TICKET_BYTE_COUNT];
        write_big_endian_u32(&mut disc_bytes, partition_offset, 0x0001_0000);

        let parse_error = WiiPartitionTicket::parse(&disc_bytes, partition_offset as u64).unwrap_err();

        assert_eq!(
            parse_error.message(),
            "wii partition ticket requires RSA-2048 signature type 0x00010001 but received 0x00010000"
        );
    }

    fn write_big_endian_u16(
        disc_bytes: &mut [u8],
        byte_offset: usize,
        value: u16,
    ) {
        disc_bytes[byte_offset..byte_offset + 2].copy_from_slice(&value.to_be_bytes());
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
}
