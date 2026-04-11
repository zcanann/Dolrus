use common_errors::DolrusError;
use emulation_gba_io::GBA_IO_REGISTER_POSTFLG_OFFSET;

use super::GbaMachine;
use crate::gba_machine::arm7tdmi_irq_delivery::synchronize_arm7tdmi_irq_entry_delay;
use crate::gba_machine::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;

impl GbaMachine {
    pub(super) fn apply_custom_halt(
        &mut self,
        halt_control: u8,
    ) -> Result<(), DolrusError> {
        self.apply_low_power_halt_control(halt_control)?;
        synchronize_arm7tdmi_irq_entry_delay(self)
    }

    pub(super) fn apply_halt(&mut self) -> Result<(), DolrusError> {
        self.apply_low_power_halt_control(0)?;
        synchronize_arm7tdmi_irq_entry_delay(self)
    }

    pub(super) fn apply_stop(&mut self) -> Result<(), DolrusError> {
        self.apply_low_power_halt_control(0x80)?;
        synchronize_arm7tdmi_irq_entry_delay(self)
    }

    fn apply_low_power_halt_control(
        &mut self,
        halt_control: u8,
    ) -> Result<(), DolrusError> {
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            let current_system_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?;
            let next_system_control = (current_system_control & 0x00FF) | (u16::from(halt_control) << 8);
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), next_system_control)
        })?;
        self.arm7tdmi_low_power_state = Some(low_power_state_for_halt_control(halt_control));
        Ok(())
    }
}

const fn low_power_state_for_halt_control(halt_control: u8) -> GbaMachineArm7tdmiLowPowerState {
    if halt_control & 0x80 == 0 {
        GbaMachineArm7tdmiLowPowerState::Halt
    } else {
        GbaMachineArm7tdmiLowPowerState::Stop
    }
}
