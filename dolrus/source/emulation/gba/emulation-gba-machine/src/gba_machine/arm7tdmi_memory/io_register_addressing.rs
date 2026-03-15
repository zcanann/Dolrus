use common_errors::DolrusError;

pub(super) const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;

pub(super) fn local_io_register_offset(address: u32) -> Result<u16, DolrusError> {
    address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())
        .ok_or_else(|| DolrusError::new(format!("GBA IO address 0x{address:08X} is outside the 16-bit register window")))
}

pub(super) fn next_halfword_address(aligned_address: u32) -> Result<u32, DolrusError> {
    aligned_address.checked_add(2).ok_or_else(|| {
        DolrusError::new(format!(
            "GBA halfword address 0x{aligned_address:08X} overflowed when advancing to the next halfword"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::{GBA_IO_START_ADDRESS, local_io_register_offset, next_halfword_address};

    #[test]
    fn converts_io_addresses_to_local_halfword_offsets() {
        assert_eq!(local_io_register_offset(GBA_IO_START_ADDRESS + 0x0054).unwrap(), 0x0054);
    }

    #[test]
    fn rejects_addresses_outside_the_16_bit_io_window() {
        let address_error = local_io_register_offset(GBA_IO_START_ADDRESS + 0x0001_0000).unwrap_err();

        assert_eq!(address_error.message(), "GBA IO address 0x04010000 is outside the 16-bit register window");
    }

    #[test]
    fn reports_overflow_when_advancing_past_the_final_halfword_address() {
        let address_error = next_halfword_address(u32::MAX).unwrap_err();

        assert_eq!(
            address_error.message(),
            "GBA halfword address 0xFFFFFFFF overflowed when advancing to the next halfword"
        );
    }
}
