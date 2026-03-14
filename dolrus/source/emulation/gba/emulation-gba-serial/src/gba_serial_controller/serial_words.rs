use common_errors::DolrusError;
use emulation_gba_io::GbaIoRegisterBank;

pub(super) fn write_serial_word(
    register_bank: &mut GbaIoRegisterBank,
    lower_register_offset: u16,
    upper_register_offset: u16,
    value: u32,
) -> Result<(), DolrusError> {
    register_bank.write_halfword(u32::from(lower_register_offset), value as u16)?;
    register_bank.write_halfword(u32::from(upper_register_offset), (value >> 16) as u16)
}

pub(super) fn read_serial_word(
    register_bank: &GbaIoRegisterBank,
    lower_register_offset: u16,
    upper_register_offset: u16,
) -> Result<u32, DolrusError> {
    Ok(u32::from(register_bank.read_halfword(u32::from(lower_register_offset))?)
        | (u32::from(register_bank.read_halfword(u32::from(upper_register_offset))?) << 16))
}
