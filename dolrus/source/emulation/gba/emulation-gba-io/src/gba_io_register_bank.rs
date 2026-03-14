use common_errors::DolrusError;
use emulation_common_bus::BusDevice;

use crate::{
    GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_REGISTER_BG2PD_OFFSET, GBA_IO_REGISTER_BG3PA_OFFSET, GBA_IO_REGISTER_BG3PD_OFFSET, GBA_IO_REGISTER_DISPCNT_OFFSET,
    GBA_IO_REGISTER_HALTCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET,
    GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SOUNDBIAS_OFFSET,
    GBA_IO_REGISTER_VCOUNT_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET, GBA_IO_REGISTER_WINDOW_BYTE_COUNT,
};

const GBA_IO_INTERRUPT_MASK: u16 = 0x3FFF;
const GBA_IO_KEYCNT_MASK: u16 = 0xC3FF;
const GBA_IO_KEYINPUT_MASK: u16 = 0x03FF;
const GBA_IO_IME_MASK: u16 = 0x0001;
const GBA_IO_POSTFLG_MASK: u8 = 0x01;
const GBA_IO_VCOUNT_MASK: u16 = 0x00FF;
const GBA_IO_WAITCNT_MASK: u16 = 0x5FFF;

const GBA_IO_DISPCNT_RESET_VALUE: u16 = 0x0080;
const GBA_IO_KEYINPUT_RESET_VALUE: u16 = GBA_IO_KEYINPUT_MASK;
const GBA_IO_RCNT_RESET_VALUE: u16 = 0x8000;
const GBA_IO_SOUNDBIAS_RESET_VALUE: u16 = 0x0200;
const GBA_IO_AFFINE_IDENTITY_RESET_VALUE: u16 = 0x0100;
const GBA_IO_SKIP_BIOS_VCOUNT_VALUE: u16 = 0x007E;

const GBA_IO_REGION_NAME: &str = "gba io";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaIoRegisterBank {
    bytes: [u8; GBA_IO_REGISTER_WINDOW_BYTE_COUNT],
}

impl Default for GbaIoRegisterBank {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaIoRegisterBank {
    pub fn new() -> Self {
        let mut register_bank = Self {
            bytes: [0; GBA_IO_REGISTER_WINDOW_BYTE_COUNT],
        };

        register_bank.write_halfword_unchecked(GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_DISPCNT_RESET_VALUE);
        register_bank.write_halfword_unchecked(GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_RCNT_RESET_VALUE);
        register_bank.set_key_input_register_value(GBA_IO_KEYINPUT_RESET_VALUE);
        register_bank.write_halfword_unchecked(GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_SOUNDBIAS_RESET_VALUE);
        register_bank.write_halfword_unchecked(GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_AFFINE_IDENTITY_RESET_VALUE);
        register_bank.write_halfword_unchecked(GBA_IO_REGISTER_BG2PD_OFFSET, GBA_IO_AFFINE_IDENTITY_RESET_VALUE);
        register_bank.write_halfword_unchecked(GBA_IO_REGISTER_BG3PA_OFFSET, GBA_IO_AFFINE_IDENTITY_RESET_VALUE);
        register_bank.write_halfword_unchecked(GBA_IO_REGISTER_BG3PD_OFFSET, GBA_IO_AFFINE_IDENTITY_RESET_VALUE);

        register_bank
    }

    pub fn display_control(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_DISPCNT_OFFSET)
    }

    pub fn interrupt_enable(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_IE_OFFSET)
    }

    pub fn interrupt_request(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_IF_OFFSET)
    }

    pub fn key_control(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_KEYCNT_OFFSET)
    }

    pub fn key_input(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_KEYINPUT_OFFSET)
    }

    pub fn master_interrupt_enable(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_IME_OFFSET)
    }

    pub fn post_boot_flag(&self) -> u8 {
        self.read_byte_unchecked(GBA_IO_REGISTER_POSTFLG_OFFSET)
    }

    pub fn read_halfword(
        &self,
        local_address: u32,
    ) -> Result<u16, DolrusError> {
        let lower_byte = self.read_u8(local_address)?;
        let upper_byte = self.read_u8(next_local_address(local_address)?)?;

        Ok(u16::from_le_bytes([lower_byte, upper_byte]))
    }

    pub fn request_interrupts(
        &mut self,
        interrupt_mask: u16,
    ) {
        let requested_interrupts = self.interrupt_request() | (interrupt_mask & GBA_IO_INTERRUPT_MASK);
        self.write_halfword_unchecked(GBA_IO_REGISTER_IF_OFFSET, requested_interrupts);
    }

    pub fn mark_skipped_bios_boot(&mut self) {
        self.set_vertical_count_value(GBA_IO_SKIP_BIOS_VCOUNT_VALUE);
        self.write_byte_unchecked(GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_POSTFLG_MASK);
    }

    pub fn set_key_input_register_value(
        &mut self,
        key_input_register_value: u16,
    ) {
        self.write_halfword_unchecked(GBA_IO_REGISTER_KEYINPUT_OFFSET, key_input_register_value & GBA_IO_KEYINPUT_MASK);
    }

    pub fn set_vertical_count_value(
        &mut self,
        vertical_count_value: u16,
    ) {
        self.write_halfword_unchecked(GBA_IO_REGISTER_VCOUNT_OFFSET, vertical_count_value & GBA_IO_VCOUNT_MASK);
    }

    pub fn vertical_count(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_VCOUNT_OFFSET)
    }

    pub fn waitstate_control(&self) -> u16 {
        self.read_halfword_unchecked(GBA_IO_REGISTER_WAITCNT_OFFSET)
    }

    pub fn write_halfword(
        &mut self,
        local_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        let [lower_byte, upper_byte] = value.to_le_bytes();
        self.write_u8(local_address, lower_byte)?;
        self.write_u8(next_local_address(local_address)?, upper_byte)
    }

    fn clear_flag_bits(
        &mut self,
        local_address: u16,
        value: u8,
    ) {
        let current_value = self.read_byte_unchecked(local_address);
        self.write_byte_unchecked(local_address, current_value & !value);
    }

    fn read_byte_unchecked(
        &self,
        local_address: u16,
    ) -> u8 {
        self.bytes[usize::from(local_address)]
    }

    fn read_halfword_unchecked(
        &self,
        local_address: u16,
    ) -> u16 {
        let lower_byte = self.read_byte_unchecked(local_address);
        let upper_byte = self.read_byte_unchecked(local_address + 1);
        u16::from_le_bytes([lower_byte, upper_byte])
    }

    fn write_byte_unchecked(
        &mut self,
        local_address: u16,
        value: u8,
    ) {
        self.bytes[usize::from(local_address)] = value;
    }

    fn write_halfword_unchecked(
        &mut self,
        local_address: u16,
        value: u16,
    ) {
        let [lower_byte, upper_byte] = value.to_le_bytes();
        self.write_byte_unchecked(local_address, lower_byte);
        self.write_byte_unchecked(local_address + 1, upper_byte);
    }

    fn write_local_byte(
        &mut self,
        local_address: u16,
        value: u8,
    ) {
        match local_address {
            GBA_IO_REGISTER_VCOUNT_OFFSET => {}
            local_address if local_address == GBA_IO_REGISTER_VCOUNT_OFFSET + 1 => {}
            GBA_IO_REGISTER_KEYINPUT_OFFSET => {}
            local_address if local_address == GBA_IO_REGISTER_KEYINPUT_OFFSET + 1 => {}
            GBA_IO_REGISTER_KEYCNT_OFFSET => self.write_byte_unchecked(local_address, value),
            local_address if local_address == GBA_IO_REGISTER_KEYCNT_OFFSET + 1 => {
                self.write_byte_unchecked(local_address, value & high_byte_mask(GBA_IO_KEYCNT_MASK));
            }
            GBA_IO_REGISTER_IE_OFFSET => self.write_byte_unchecked(local_address, value),
            local_address if local_address == GBA_IO_REGISTER_IE_OFFSET + 1 => {
                self.write_byte_unchecked(local_address, value & high_byte_mask(GBA_IO_INTERRUPT_MASK));
            }
            GBA_IO_REGISTER_IF_OFFSET => self.clear_flag_bits(local_address, value),
            local_address if local_address == GBA_IO_REGISTER_IF_OFFSET + 1 => {
                self.clear_flag_bits(local_address, value & high_byte_mask(GBA_IO_INTERRUPT_MASK));
            }
            GBA_IO_REGISTER_WAITCNT_OFFSET => self.write_byte_unchecked(local_address, value),
            local_address if local_address == GBA_IO_REGISTER_WAITCNT_OFFSET + 1 => {
                self.write_byte_unchecked(local_address, value & high_byte_mask(GBA_IO_WAITCNT_MASK));
            }
            GBA_IO_REGISTER_IME_OFFSET => self.write_byte_unchecked(local_address, value & (GBA_IO_IME_MASK as u8)),
            local_address if local_address == GBA_IO_REGISTER_IME_OFFSET + 1 => {
                self.write_byte_unchecked(local_address, 0);
            }
            GBA_IO_REGISTER_POSTFLG_OFFSET => self.write_byte_unchecked(local_address, value & GBA_IO_POSTFLG_MASK),
            GBA_IO_REGISTER_HALTCNT_OFFSET => self.write_byte_unchecked(local_address, value),
            _ => self.write_byte_unchecked(local_address, value),
        }
    }
}

impl BusDevice for GbaIoRegisterBank {
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        let local_index = checked_local_index(address)?;
        Ok(self.bytes[local_index])
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let local_address = checked_local_address(address)?;
        self.write_local_byte(local_address, value);
        Ok(())
    }
}

fn checked_local_address(address: u32) -> Result<u16, DolrusError> {
    checked_local_index(address)?;
    Ok(address as u16)
}

fn checked_local_index(address: u32) -> Result<usize, DolrusError> {
    let local_index = address as usize;
    if local_index >= GBA_IO_REGISTER_WINDOW_BYTE_COUNT {
        return Err(out_of_range_error(address));
    }

    Ok(local_index)
}

fn high_byte_mask(mask: u16) -> u8 {
    (mask >> 8) as u8
}

fn next_local_address(local_address: u32) -> Result<u32, DolrusError> {
    local_address
        .checked_add(1)
        .ok_or_else(|| out_of_range_error(local_address))
}

fn out_of_range_error(local_address: u32) -> DolrusError {
    DolrusError::new(format!("{GBA_IO_REGION_NAME} local address 0x{local_address:08X} is out of range"))
}

#[cfg(test)]
mod tests {
    use emulation_common_bus::BusDevice;

    use super::GbaIoRegisterBank;
    use crate::{
        GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_REGISTER_BG2PD_OFFSET, GBA_IO_REGISTER_BG3PA_OFFSET, GBA_IO_REGISTER_BG3PD_OFFSET, GBA_IO_REGISTER_IE_OFFSET,
        GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET, GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET,
        GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_VCOUNT_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET,
    };

    #[test]
    fn initializes_mgba_reset_visible_register_defaults() {
        let register_bank = GbaIoRegisterBank::new();

        assert_eq!(register_bank.display_control(), 0x0080);
        assert_eq!(
            register_bank
                .read_halfword(u32::from(GBA_IO_REGISTER_RCNT_OFFSET))
                .unwrap(),
            0x8000
        );
        assert_eq!(register_bank.key_input(), 0x03FF);
        assert_eq!(
            register_bank
                .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET))
                .unwrap(),
            0x0200
        );
        assert_eq!(
            register_bank
                .read_halfword(u32::from(GBA_IO_REGISTER_BG2PA_OFFSET))
                .unwrap(),
            0x0100
        );
        assert_eq!(
            register_bank
                .read_halfword(u32::from(GBA_IO_REGISTER_BG2PD_OFFSET))
                .unwrap(),
            0x0100
        );
        assert_eq!(
            register_bank
                .read_halfword(u32::from(GBA_IO_REGISTER_BG3PA_OFFSET))
                .unwrap(),
            0x0100
        );
        assert_eq!(
            register_bank
                .read_halfword(u32::from(GBA_IO_REGISTER_BG3PD_OFFSET))
                .unwrap(),
            0x0100
        );
    }

    #[test]
    fn marks_skip_bios_postboot_state_without_touching_other_registers() {
        let mut register_bank = GbaIoRegisterBank::new();

        register_bank.mark_skipped_bios_boot();

        assert_eq!(register_bank.vertical_count(), 0x007E);
        assert_eq!(register_bank.post_boot_flag(), 0x01);
        assert_eq!(register_bank.display_control(), 0x0080);
    }

    #[test]
    fn applies_masks_to_keypad_interrupt_waitstate_and_ime_registers() {
        let mut register_bank = GbaIoRegisterBank::new();

        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_KEYCNT_OFFSET), 0xFFFF)
            .unwrap();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_IE_OFFSET), 0xFFFF)
            .unwrap();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0xFFFF)
            .unwrap();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_IME_OFFSET), 0xFFFF)
            .unwrap();

        assert_eq!(register_bank.key_control(), 0xC3FF);
        assert_eq!(register_bank.interrupt_enable(), 0x3FFF);
        assert_eq!(register_bank.waitstate_control(), 0x5FFF);
        assert_eq!(register_bank.master_interrupt_enable(), 0x0001);
    }

    #[test]
    fn clears_requested_interrupt_bits_when_if_is_written() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank.request_interrupts(0x03FF);

        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), 0x03FF)
            .unwrap();

        assert_eq!(register_bank.interrupt_request(), 0x0000);
    }

    #[test]
    fn ignores_cpu_writes_to_read_only_keyinput_and_vcount_bytes() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank.set_key_input_register_value(0x0123);
        register_bank.set_vertical_count_value(0x0055);

        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_KEYINPUT_OFFSET), 0x0000)
            .unwrap();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_VCOUNT_OFFSET), 0x00AA)
            .unwrap();

        assert_eq!(register_bank.key_input(), 0x0123);
        assert_eq!(register_bank.vertical_count(), 0x0055);
    }

    #[test]
    fn exposes_the_post_boot_flag_as_a_single_byte_register() {
        let mut register_bank = GbaIoRegisterBank::new();

        register_bank
            .write_u8(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET), 0xFF)
            .unwrap();

        assert_eq!(
            register_bank
                .read_u8(u32::from(GBA_IO_REGISTER_POSTFLG_OFFSET))
                .unwrap(),
            0x01
        );
    }

    #[test]
    fn reports_out_of_range_accesses() {
        let register_bank = GbaIoRegisterBank::new();

        let read_error = register_bank.read_u8(0x400).unwrap_err();

        assert_eq!(read_error.message(), "gba io local address 0x00000400 is out of range");
    }
}
