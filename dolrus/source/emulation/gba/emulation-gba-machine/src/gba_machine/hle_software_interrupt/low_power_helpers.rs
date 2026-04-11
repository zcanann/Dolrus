use common_errors::DolrusError;

use super::GbaMachine;
use crate::gba_machine::arm7tdmi_irq_delivery::synchronize_arm7tdmi_irq_entry_delay;
use crate::gba_machine::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;

impl GbaMachine {
    pub(super) fn apply_halt(&mut self) -> Result<(), DolrusError> {
        self.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Halt);
        synchronize_arm7tdmi_irq_entry_delay(self)
    }

    pub(super) fn apply_stop(&mut self) -> Result<(), DolrusError> {
        self.arm7tdmi_low_power_state = Some(GbaMachineArm7tdmiLowPowerState::Stop);
        synchronize_arm7tdmi_irq_entry_delay(self)
    }
}
