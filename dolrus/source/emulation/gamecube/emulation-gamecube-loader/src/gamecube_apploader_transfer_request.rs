#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GameCubeApploaderTransferRequest {
    target_address: u32,
    byte_count: u32,
    disc_offset_word_units: u32,
}

impl GameCubeApploaderTransferRequest {
    pub const fn from_surface_word_values(
        target_address: u32,
        byte_count: u32,
        disc_offset_word_units: u32,
    ) -> Self {
        Self::new(target_address, byte_count, disc_offset_word_units)
    }

    pub const fn new(
        target_address: u32,
        byte_count: u32,
        disc_offset_word_units: u32,
    ) -> Self {
        Self {
            target_address,
            byte_count,
            disc_offset_word_units,
        }
    }

    pub const fn target_address(self) -> u32 {
        self.target_address
    }

    pub const fn byte_count(self) -> u32 {
        self.byte_count
    }

    pub const fn disc_offset_word_units(self) -> u32 {
        self.disc_offset_word_units
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeApploaderTransferRequest;

    #[test]
    fn reports_each_apploader_transfer_request_field() {
        let transfer_request = GameCubeApploaderTransferRequest::new(0x8000_3100, 0x240, 0x0C00);

        assert_eq!(transfer_request.target_address(), 0x8000_3100);
        assert_eq!(transfer_request.byte_count(), 0x240);
        assert_eq!(transfer_request.disc_offset_word_units(), 0x0C00);
    }

    #[test]
    fn reconstructs_the_transfer_request_from_staged_surface_words() {
        let transfer_request = GameCubeApploaderTransferRequest::from_surface_word_values(0x8000_3100, 0x240, 0x0C00);

        assert_eq!(transfer_request, GameCubeApploaderTransferRequest::new(0x8000_3100, 0x240, 0x0C00));
    }
}
