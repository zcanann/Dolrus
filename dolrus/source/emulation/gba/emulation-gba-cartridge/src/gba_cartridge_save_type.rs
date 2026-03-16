#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaCartridgeSaveType {
    Eeprom,
    Flash512,
    Flash1M,
    Sram,
}
