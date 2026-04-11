use common_errors::DolrusError;

use super::super::GbaMachine;

impl GbaMachine {
    pub(super) fn apply_stubbed_hle_call(&mut self) -> Result<(), DolrusError> {
        Ok(())
    }
}
