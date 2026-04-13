#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiApploaderLoadMetadata {
    offset_bytes: u64,
    absolute_offset_bytes: u64,
    build_date_bytes: [u8; 16],
    entry_point_address: u32,
    code_size_bytes: u32,
    trailer_size_bytes: u32,
    total_byte_count: u64,
}

impl WiiApploaderLoadMetadata {
    pub(crate) const fn new(
        offset_bytes: u64,
        absolute_offset_bytes: u64,
        build_date_bytes: [u8; 16],
        entry_point_address: u32,
        code_size_bytes: u32,
        trailer_size_bytes: u32,
        total_byte_count: u64,
    ) -> Self {
        Self {
            offset_bytes,
            absolute_offset_bytes,
            build_date_bytes,
            entry_point_address,
            code_size_bytes,
            trailer_size_bytes,
            total_byte_count,
        }
    }

    pub const fn offset_bytes(self) -> u64 {
        self.offset_bytes
    }

    pub const fn absolute_offset_bytes(self) -> u64 {
        self.absolute_offset_bytes
    }

    pub const fn build_date_bytes(self) -> [u8; 16] {
        self.build_date_bytes
    }

    pub fn build_date_text(self) -> String {
        let build_date_end_index = self
            .build_date_bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(self.build_date_bytes.len());
        String::from_utf8_lossy(&self.build_date_bytes[..build_date_end_index])
            .trim_end()
            .to_owned()
    }

    pub const fn entry_point_address(self) -> u32 {
        self.entry_point_address
    }

    pub const fn code_size_bytes(self) -> u32 {
        self.code_size_bytes
    }

    pub const fn trailer_size_bytes(self) -> u32 {
        self.trailer_size_bytes
    }

    pub const fn total_byte_count(self) -> u64 {
        self.total_byte_count
    }
}

#[cfg(test)]
mod tests {
    use super::WiiApploaderLoadMetadata;

    #[test]
    fn trims_nul_padding_when_rendering_build_date_text() {
        let metadata = WiiApploaderLoadMetadata::new(
            0x2440,
            0x72440,
            [
                b'2', b'0', b'0', b'6', b'/', b'0', b'8', b'/', b'1', b'0', 0, 0, 0, 0, 0, 0,
            ],
            0x8120_0000,
            0x1800,
            0x80,
            0x18A0,
        );

        assert_eq!(metadata.build_date_text(), "2006/08/10");
    }
}
