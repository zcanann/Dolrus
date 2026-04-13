#[cfg(test)]
use common_errors::DolrusError;

use super::GameCubeMachine;

impl GameCubeMachine {
    #[cfg(test)]
    pub(crate) fn read_main_ram_bytes(
        &self,
        start_address: u32,
        byte_count: usize,
    ) -> Result<&[u8], DolrusError> {
        self.main_ram.read_bytes(start_address, byte_count)
    }
}
