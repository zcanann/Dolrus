use common_errors::DolrusError;
use emulation_gba_io::{GBA_IO_REGISTER_POSTFLG_OFFSET, GbaIoRegisterBank};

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
    arm7tdmi_halted: &mut bool,
) -> Result<(), DolrusError> {
    let post_boot_flag_was_set = register_bank.post_boot_flag() != 0;
    let current_system_control = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))?;
    let next_system_control = (current_system_control & 0x00FF) | (u16::from(value) << 8);
    register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), next_system_control)?;

    if post_boot_flag_was_set && value & GBA_STOP_REQUEST_BIT == 0 {
        *arm7tdmi_halted = true;
    }

    Ok(())
}

pub(crate) fn write_system_control_halfword(
    register_bank: &mut GbaIoRegisterBank,
    value: u16,
    arm7tdmi_halted: &mut bool,
) -> Result<(), DolrusError> {
    let post_boot_flag_was_set = register_bank.post_boot_flag() != 0;
    let [_post_boot_flag, halt_control] = value.to_le_bytes();
    register_bank.write_halfword(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), value)?;

    if post_boot_flag_was_set && halt_control & GBA_STOP_REQUEST_BIT == 0 {
        *arm7tdmi_halted = true;
    }

    Ok(())
}
