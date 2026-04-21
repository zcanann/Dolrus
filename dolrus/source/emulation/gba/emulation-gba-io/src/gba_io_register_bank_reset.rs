use crate::gba_io_register_bank::GbaIoRegisterBank;
use crate::{
    GBA_IO_INTERNAL_EXWAITCNT_HI_OFFSET, GBA_IO_INTERNAL_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_REGISTER_BG2PD_OFFSET,
    GBA_IO_REGISTER_BG3PA_OFFSET, GBA_IO_REGISTER_BG3PD_OFFSET, GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SOUNDBIAS_OFFSET,
};

const GBA_IO_DISPCNT_RESET_VALUE: u16 = 0x0080;
const GBA_IO_KEYINPUT_RESET_VALUE: u16 = 0x03FF;
const GBA_IO_RCNT_RESET_VALUE: u16 = 0x8000;
const GBA_IO_SOUNDBIAS_RESET_VALUE: u16 = 0x0200;
const GBA_IO_AFFINE_IDENTITY_RESET_VALUE: u16 = 0x0100;
const GBA_IO_INTERNAL_EXWAITCNT_LO_RESET_VALUE: u16 = 0x0020;
const GBA_IO_INTERNAL_EXWAITCNT_HI_RESET_VALUE: u16 = 0x0D00;

impl GbaIoRegisterBank {
    pub fn reset_to_power_on_defaults(&mut self) {
        self.bytes.fill(0);
        self.reset_interrupt_control_state_generation();
        self.initialize_reset_values();
        self.reset_waitstate_timing_generation();
    }

    pub(crate) fn initialize_reset_values(&mut self) {
        self.write_halfword_unchecked(GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_DISPCNT_RESET_VALUE);
        self.write_halfword_unchecked(GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_RCNT_RESET_VALUE);
        self.set_key_input_register_value(GBA_IO_KEYINPUT_RESET_VALUE);
        self.write_halfword_unchecked(GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_SOUNDBIAS_RESET_VALUE);
        self.write_halfword_unchecked(GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_AFFINE_IDENTITY_RESET_VALUE);
        self.write_halfword_unchecked(GBA_IO_REGISTER_BG2PD_OFFSET, GBA_IO_AFFINE_IDENTITY_RESET_VALUE);
        self.write_halfword_unchecked(GBA_IO_REGISTER_BG3PA_OFFSET, GBA_IO_AFFINE_IDENTITY_RESET_VALUE);
        self.write_halfword_unchecked(GBA_IO_REGISTER_BG3PD_OFFSET, GBA_IO_AFFINE_IDENTITY_RESET_VALUE);
        self.write_halfword_unchecked(GBA_IO_INTERNAL_EXWAITCNT_LO_OFFSET, GBA_IO_INTERNAL_EXWAITCNT_LO_RESET_VALUE);
        self.write_halfword_unchecked(GBA_IO_INTERNAL_EXWAITCNT_HI_OFFSET, GBA_IO_INTERNAL_EXWAITCNT_HI_RESET_VALUE);
    }
}
