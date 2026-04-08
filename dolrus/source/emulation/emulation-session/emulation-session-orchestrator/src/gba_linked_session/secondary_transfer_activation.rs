use common_errors::DolrusError;
use emulation_gba_machine::GbaMachine;

use super::GbaLinkedSession;

impl GbaLinkedSession {
    pub(super) fn activate_secondary_transfers_with_elapsed<ActivateTransfer>(
        &mut self,
        elapsed_transfer_cycle_count: u32,
        mut activate_transfer: ActivateTransfer,
    ) -> Result<(), DolrusError>
    where
        ActivateTransfer: FnMut(&mut GbaMachine) -> Result<(), DolrusError>,
    {
        for secondary_machine_index in 1..self.machines.len() {
            let secondary_machine = self.machine_mut(secondary_machine_index)?;
            activate_transfer(secondary_machine)?;
            if elapsed_transfer_cycle_count != 0 {
                secondary_machine.advance_serial_transfer_cycles(elapsed_transfer_cycle_count);
            }
        }

        Ok(())
    }
}
