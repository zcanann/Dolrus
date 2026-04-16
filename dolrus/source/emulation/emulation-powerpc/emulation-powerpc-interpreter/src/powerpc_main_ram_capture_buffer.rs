use crate::{PowerPcMainRamCaptureAddressRange, PowerPcMainRamReadCapture, PowerPcMainRamWriteCapture};

#[derive(Debug)]
pub struct PowerPcMainRamCaptureBuffer {
    instruction_step_index: u64,
    capture_address_range: Option<PowerPcMainRamCaptureAddressRange>,
    remaining_read_capture_capacity: usize,
    remaining_write_capture_capacity: usize,
    captured_reads: Vec<PowerPcMainRamReadCapture>,
    captured_writes: Vec<PowerPcMainRamWriteCapture>,
}

impl PowerPcMainRamCaptureBuffer {
    pub fn new(
        maximum_read_capture_count: usize,
        maximum_write_capture_count: usize,
        capture_address_range: Option<PowerPcMainRamCaptureAddressRange>,
    ) -> Self {
        Self {
            instruction_step_index: 0,
            capture_address_range,
            remaining_read_capture_capacity: maximum_read_capture_count,
            remaining_write_capture_capacity: maximum_write_capture_count,
            captured_reads: Vec::with_capacity(maximum_read_capture_count),
            captured_writes: Vec::with_capacity(maximum_write_capture_count),
        }
    }

    pub fn set_instruction_step_index(
        &mut self,
        instruction_step_index: u64,
    ) {
        self.instruction_step_index = instruction_step_index;
    }

    pub const fn has_remaining_capture_capacity(&self) -> bool {
        self.remaining_read_capture_capacity > 0 || self.remaining_write_capture_capacity > 0
    }

    pub fn capture_read(
        &mut self,
        address: u32,
        byte_width: u8,
        value: u32,
    ) {
        if self.remaining_read_capture_capacity == 0 || !self.should_capture_access(address, byte_width) {
            return;
        }

        self.captured_reads
            .push(PowerPcMainRamReadCapture::new(self.instruction_step_index, address, byte_width, value));
        self.remaining_read_capture_capacity -= 1;
    }

    pub fn capture_write(
        &mut self,
        address: u32,
        byte_width: u8,
        value: u32,
    ) {
        if self.remaining_write_capture_capacity == 0 || !self.should_capture_access(address, byte_width) {
            return;
        }

        self.captured_writes
            .push(PowerPcMainRamWriteCapture::new(self.instruction_step_index, address, byte_width, value));
        self.remaining_write_capture_capacity -= 1;
    }

    pub fn finish(self) -> (Vec<PowerPcMainRamReadCapture>, Vec<PowerPcMainRamWriteCapture>) {
        (self.captured_reads, self.captured_writes)
    }

    fn should_capture_access(
        &self,
        address: u32,
        byte_width: u8,
    ) -> bool {
        match self.capture_address_range {
            Some(capture_address_range) => capture_address_range.overlaps(address, byte_width),
            None => true,
        }
    }
}
