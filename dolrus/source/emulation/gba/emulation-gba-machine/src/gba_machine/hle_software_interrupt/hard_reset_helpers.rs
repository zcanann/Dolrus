use common_errors::DolrusError;

use super::super::GbaMachine;

impl GbaMachine {
    pub(super) fn apply_hard_reset(&mut self) -> Result<(), DolrusError> {
        if self.loaded_program_boot_path()?.is_none() {
            return self.apply_stubbed_hle_call();
        }

        self.initialize_loaded_program_entry()?;
        Ok(())
    }
}
