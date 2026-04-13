use common_errors::DolrusError;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GcWiiFileSystemTableImage {
    bytes: Vec<u8>,
}

impl GcWiiFileSystemTableImage {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn byte_count(&self) -> usize {
        self.bytes.len()
    }

    pub fn read_bytes(
        &self,
        start_offset_bytes: u64,
        byte_count: u64,
    ) -> Result<&[u8], DolrusError> {
        let start_offset = usize::try_from(start_offset_bytes).map_err(|_| {
            DolrusError::new(format!(
                "gc/wii file system table image start offset {start_offset_bytes} does not fit in host usize"
            ))
        })?;
        let byte_count = usize::try_from(byte_count)
            .map_err(|_| DolrusError::new(format!("gc/wii file system table image byte count {byte_count} does not fit in host usize")))?;
        let end_offset = start_offset.checked_add(byte_count).ok_or_else(|| {
            DolrusError::new(format!(
                "gc/wii file system table image byte range starting at {start_offset_bytes} with {byte_count} bytes overflowed"
            ))
        })?;
        if end_offset > self.bytes.len() {
            return Err(DolrusError::new(format!(
                "gc/wii file system table image byte range {start_offset_bytes}..{} exceeds the image size {}",
                start_offset_bytes + (byte_count as u64),
                self.bytes.len()
            )));
        }

        Ok(&self.bytes[start_offset..end_offset])
    }
}

#[cfg(test)]
mod tests {
    use super::GcWiiFileSystemTableImage;

    #[test]
    fn reads_slices_back_from_the_fst_image() {
        let fst_image = GcWiiFileSystemTableImage::new((0..0x40).collect());

        assert_eq!(fst_image.byte_count(), 0x40);
        assert_eq!(fst_image.bytes()[0x10], 0x10);
        assert_eq!(fst_image.read_bytes(0x08, 4).unwrap(), &[0x08, 0x09, 0x0A, 0x0B]);
    }

    #[test]
    fn rejects_ranges_past_the_fst_image_end() {
        let fst_image = GcWiiFileSystemTableImage::new(vec![0; 0x20]);

        let read_error = fst_image.read_bytes(0x1E, 4).unwrap_err();

        assert_eq!(
            read_error.message(),
            "gc/wii file system table image byte range 30..34 exceeds the image size 32"
        );
    }
}
