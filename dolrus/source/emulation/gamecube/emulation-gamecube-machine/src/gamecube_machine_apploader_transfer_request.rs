#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GameCubeMachineApploaderTransferRequest {
    target_address: u32,
    byte_count: u32,
    disc_offset_word_units: u32,
}

impl GameCubeMachineApploaderTransferRequest {
    pub(crate) const fn new(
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

    pub(crate) const fn target_address(self) -> u32 {
        self.target_address
    }

    pub(crate) const fn byte_count(self) -> u32 {
        self.byte_count
    }

    pub(crate) const fn disc_offset_word_units(self) -> u32 {
        self.disc_offset_word_units
    }
}

#[cfg(test)]
mod tests {
    use super::GameCubeMachineApploaderTransferRequest;

    #[test]
    fn reports_each_apploader_transfer_request_field() {
        let transfer_request = GameCubeMachineApploaderTransferRequest::new(0x8000_3100, 0x240, 0x0C00);

        assert_eq!(transfer_request.target_address(), 0x8000_3100);
        assert_eq!(transfer_request.byte_count(), 0x240);
        assert_eq!(transfer_request.disc_offset_word_units(), 0x0C00);
    }
}
