use common_errors::DolrusError;

const GC_WII_APPLOADER_DISC_OFFSET_WORD_BYTE_COUNT: u64 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GcWiiApploaderTransferRequest {
    target_address: u32,
    byte_count: u32,
    disc_offset_word_units: u32,
}

impl GcWiiApploaderTransferRequest {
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

/// Services one GC/Wii apploader transfer request by validating the target range and copying payload bytes into MEM1.
pub fn service_gc_wii_apploader_transfer_request<ValidateTransferTargetRange, CopyTransferBytes>(
    transfer_request: GcWiiApploaderTransferRequest,
    validate_transfer_target_range: ValidateTransferTargetRange,
    copy_transfer_bytes: CopyTransferBytes,
) -> Result<(), DolrusError>
where
    ValidateTransferTargetRange: FnOnce(GcWiiApploaderTransferRequest) -> Result<(), DolrusError>,
    CopyTransferBytes: FnOnce(u32, u64, u64) -> Result<(), DolrusError>,
{
    if transfer_request.byte_count() == 0 {
        return Ok(());
    }

    validate_transfer_target_range(transfer_request)?;
    let disc_offset_bytes = u64::from(transfer_request.disc_offset_word_units()) * GC_WII_APPLOADER_DISC_OFFSET_WORD_BYTE_COUNT;

    copy_transfer_bytes(transfer_request.target_address(), disc_offset_bytes, u64::from(transfer_request.byte_count()))
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use common_errors::DolrusError;

    use super::{GcWiiApploaderTransferRequest, service_gc_wii_apploader_transfer_request};

    #[test]
    fn reports_each_transfer_request_field() {
        let transfer_request = GcWiiApploaderTransferRequest::new(0x8000_3100, 0x240, 0x0C00);

        assert_eq!(transfer_request.target_address(), 0x8000_3100);
        assert_eq!(transfer_request.byte_count(), 0x240);
        assert_eq!(transfer_request.disc_offset_word_units(), 0x0C00);
    }

    #[test]
    fn reconstructs_the_transfer_request_from_staged_surface_words() {
        let transfer_request = GcWiiApploaderTransferRequest::from_surface_word_values(0x8000_3100, 0x240, 0x0C00);

        assert_eq!(transfer_request, GcWiiApploaderTransferRequest::new(0x8000_3100, 0x240, 0x0C00));
    }

    #[test]
    fn treats_zero_length_transfer_requests_as_no_ops() {
        let validate_call_count = Cell::new(0u32);
        let copy_call_count = Cell::new(0u32);

        service_gc_wii_apploader_transfer_request(
            GcWiiApploaderTransferRequest::new(0x8000_3100, 0, 0x0C00),
            |_| {
                validate_call_count.set(validate_call_count.get() + 1);
                Ok(())
            },
            |_, _, _| {
                copy_call_count.set(copy_call_count.get() + 1);
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(validate_call_count.get(), 0);
        assert_eq!(copy_call_count.get(), 0);
    }

    #[test]
    fn validates_the_transfer_target_before_copying_payload_bytes() {
        let copy_call_count = Cell::new(0u32);
        let validation_error = service_gc_wii_apploader_transfer_request(
            GcWiiApploaderTransferRequest::new(0x8000_3100, 0x20, 0x0C00),
            |_| Err(DolrusError::new("target validation failed")),
            |_, _, _| {
                copy_call_count.set(copy_call_count.get() + 1);
                Ok(())
            },
        )
        .unwrap_err();

        assert_eq!(validation_error.message(), "target validation failed");
        assert_eq!(copy_call_count.get(), 0);
    }

    #[test]
    fn converts_word_offsets_to_byte_offsets_before_copying_payload_bytes() {
        let copied_ranges = RefCell::new(Vec::<(u32, u64, u64)>::new());

        service_gc_wii_apploader_transfer_request(
            GcWiiApploaderTransferRequest::new(0x8000_3200, 0x30, 0x0C10),
            |_| Ok(()),
            |target_address, disc_offset_bytes, byte_count| {
                copied_ranges
                    .borrow_mut()
                    .push((target_address, disc_offset_bytes, byte_count));
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(*copied_ranges.borrow(), vec![(0x8000_3200, 0x3040, 0x30)]);
    }

    #[test]
    fn propagates_copy_failures() {
        let copy_error = service_gc_wii_apploader_transfer_request(
            GcWiiApploaderTransferRequest::new(0x8000_3200, 0x30, 0x0C10),
            |_| Ok(()),
            |_, _, _| Err(DolrusError::new("copy failed")),
        )
        .unwrap_err();

        assert_eq!(copy_error.message(), "copy failed");
    }
}
