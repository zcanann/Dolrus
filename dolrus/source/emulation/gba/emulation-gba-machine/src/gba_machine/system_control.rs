use common_errors::DolrusError;
use emulation_gba_io::{GBA_IO_REGISTER_POSTFLG_OFFSET, GbaIoRegisterBank};

use super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;

const GBA_STOP_REQUEST_BIT: u8 = 0x80;

pub(crate) fn write_post_boot_flag(
    register_bank: &mut GbaIoRegisterBank,
    value: u8,
) -> Result<(), DolrusError> {
    let current_system_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?;
    let next_system_control = (current_system_control & 0xFF00) | u16::from(value);

    register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), next_system_control)
}

pub(crate) fn write_halt_control_byte(
    register_bank: &mut GbaIoRegisterBank,
    value: u8,
    arm7tdmi_low_power_state: &mut Option<GbaMachineArm7tdmiLowPowerState>,
) -> Result<(), DolrusError> {
    let current_system_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?;
    let next_system_control = (current_system_control & 0x00FF) | (u16::from(value) << 8);
    register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), next_system_control)?;

    if system_control_writes_are_enabled(current_system_control) {
        *arm7tdmi_low_power_state = Some(low_power_state_for_halt_control(value));
    }

    Ok(())
}

pub(crate) fn write_system_control_halfword(
    register_bank: &mut GbaIoRegisterBank,
    value: u16,
    arm7tdmi_low_power_state: &mut Option<GbaMachineArm7tdmiLowPowerState>,
) -> Result<(), DolrusError> {
    let current_system_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?;
    let [_post_boot_flag, halt_control] = value.to_le_bytes();
    register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), value)?;

    if system_control_writes_are_enabled(current_system_control) {
        *arm7tdmi_low_power_state = Some(low_power_state_for_halt_control(halt_control));
    }

    Ok(())
}

const fn system_control_writes_are_enabled(current_system_control: u16) -> bool {
    current_system_control != 0
}

const fn low_power_state_for_halt_control(halt_control: u8) -> GbaMachineArm7tdmiLowPowerState {
    if halt_control & GBA_STOP_REQUEST_BIT == 0 {
        GbaMachineArm7tdmiLowPowerState::Halt
    } else {
        GbaMachineArm7tdmiLowPowerState::Stop
    }
}

#[cfg(test)]
mod tests {
    use emulation_gba_io::GBA_IO_REGISTER_POSTFLG_OFFSET;

    use super::{GbaIoRegisterBank, GbaMachineArm7tdmiLowPowerState, write_halt_control_byte, write_system_control_halfword};

    #[test]
    fn halt_control_byte_still_enters_halt_when_only_stale_visible_haltcnt_bits_remain() {
        let mut register_bank = GbaIoRegisterBank::new();
        let mut low_power_state = None;
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 0x5500)
            .unwrap();

        write_halt_control_byte(&mut register_bank, 0x00, &mut low_power_state).unwrap();

        assert_eq!(low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Halt));
        assert_eq!(
            register_bank
                .read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))
                .unwrap(),
            0x0000
        );
    }

    #[test]
    fn system_control_halfword_still_enters_stop_when_only_stale_visible_haltcnt_bits_remain() {
        let mut register_bank = GbaIoRegisterBank::new();
        let mut low_power_state = None;
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 0x5500)
            .unwrap();

        write_system_control_halfword(&mut register_bank, 0xD500, &mut low_power_state).unwrap();

        assert_eq!(low_power_state, Some(GbaMachineArm7tdmiLowPowerState::Stop));
        assert_eq!(
            register_bank
                .read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))
                .unwrap(),
            0x5500
        );
    }
}
