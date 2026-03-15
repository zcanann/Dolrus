use common_errors::DolrusError;

use crate::GbaLinkedSession;

impl GbaLinkedSession {
    pub fn set_pressed_keys(
        &mut self,
        console_index: usize,
        pressed_keys_mask: u16,
    ) -> Result<bool, DolrusError> {
        self.machine_mut(console_index)?
            .set_pressed_keys(pressed_keys_mask)
    }
}
