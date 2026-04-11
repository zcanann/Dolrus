use common_errors::DolrusError;

use super::super::GbaMachine;

impl GbaMachine {
    pub(super) fn apply_multiboot(&mut self) -> Result<(), DolrusError> {
        if self.staged_multiboot_payload_byte_count == 0 {
            return self.apply_stubbed_hle_call();
        }

        self.initialize_staged_multiboot_entry()
    }
}
