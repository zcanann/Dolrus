use common_errors::DolrusError;

use super::super::GbaMachine;

impl GbaMachine {
    pub(super) fn apply_sound_bias(
        &mut self,
        _bias_level: u32,
    ) -> Result<(), DolrusError> {
        Ok(())
    }
}
