use crate::gba_io_register_bank::GbaIoRegisterBank;
use crate::{
    GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG1CNT_OFFSET, GBA_IO_REGISTER_BG2CNT_OFFSET, GBA_IO_REGISTER_BG3CNT_OFFSET,
    GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_BLDCNT_OFFSET, GBA_IO_REGISTER_BLDY_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET,
    GBA_IO_REGISTER_DMA0CNT_HI_OFFSET, GBA_IO_REGISTER_DMA1CNT_HI_OFFSET, GBA_IO_REGISTER_DMA2CNT_HI_OFFSET, GBA_IO_REGISTER_DMA3CNT_HI_OFFSET,
    GBA_IO_REGISTER_HALTCNT_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET,
    GBA_IO_REGISTER_KEYINPUT_OFFSET, GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET,
    GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_TM1CNT_HI_OFFSET,
    GBA_IO_REGISTER_TM2CNT_HI_OFFSET, GBA_IO_REGISTER_TM3CNT_HI_OFFSET, GBA_IO_REGISTER_VCOUNT_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET,
    GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaBackgroundId,
};

const GBA_IO_BG0_BG1_CONTROL_MASK: u16 = 0xDFFF;
const GBA_IO_BG2_BG3_CONTROL_MASK: u16 = 0xFFFF;
const GBA_IO_BG_OFFSET_MASK: u16 = 0x01FF;
const GBA_IO_BLEND_ALPHA_MASK: u16 = 0x1F1F;
const GBA_IO_BLEND_CONTROL_MASK: u16 = 0x3FFF;
const GBA_IO_BRIGHTNESS_COEFFICIENT_MASK: u16 = 0x001F;
pub(crate) const GBA_IO_DISPSTAT_MASK: u16 = 0xFF3F;
pub(crate) const GBA_IO_INTERRUPT_MASK: u16 = 0x3FFF;
const GBA_IO_DMA_CONTROL_LOW_BYTE_MASK: u8 = 0xE0;
const GBA_IO_DMA_CONTROL_HIGH_BYTE_MASK: u8 = 0xF7;
const GBA_IO_DMA3_CONTROL_HIGH_BYTE_MASK: u8 = 0xFF;
const GBA_IO_DISPSTAT_CPU_WRITABLE_LOW_BYTE_MASK: u8 = 0x38;
const GBA_IO_KEYCNT_MASK: u16 = 0xC3FF;
const GBA_IO_IME_MASK: u16 = 0x0001;
const GBA_IO_HALTCNT_VISIBLE_MASK: u8 = 0x7F;
pub(crate) const GBA_IO_POSTFLG_MASK: u8 = 0x01;
pub(crate) const GBA_IO_KEYINPUT_MASK: u16 = 0x03FF;
pub(crate) const GBA_IO_RCNT_MASK: u16 = 0xC1FF;
pub(crate) const GBA_IO_SERIAL_CONTROL_MASK: u16 = 0x7FFF;
const GBA_IO_SOUND1CNT_LO_MASK: u16 = 0x007F;
const GBA_IO_SOUND1CNT_HI_MASK: u16 = 0xFFC0;
const GBA_IO_SOUND1CNT_X_MASK: u16 = 0x4000;
const GBA_IO_SOUND2CNT_LO_MASK: u16 = 0xFFC0;
const GBA_IO_SOUND2CNT_HI_MASK: u16 = 0x4000;
const GBA_IO_SOUND3CNT_LO_MASK: u16 = 0x00E0;
const GBA_IO_SOUND3CNT_HI_MASK: u16 = 0xE000;
const GBA_IO_SOUND3CNT_X_MASK: u16 = 0x4000;
const GBA_IO_SOUND4CNT_LO_MASK: u16 = 0xFF00;
const GBA_IO_SOUND4CNT_HI_MASK: u16 = 0x40FF;
const GBA_IO_SOUNDCNT_LO_MASK: u16 = 0xFF77;
const GBA_IO_SOUNDCNT_HI_MASK: u16 = 0x770F;
const GBA_IO_SOUNDCNT_X_MASK: u16 = 0x0080;
const GBA_IO_SOUNDBIAS_MASK: u16 = 0xC3FE;
const GBA_IO_TIMER_CONTROL_MASK: u16 = 0x00C7;
pub(crate) const GBA_IO_VCOUNT_MASK: u16 = 0x00FF;
const GBA_IO_WAITCNT_MASK: u16 = 0x5FFF;
const GBA_IO_WINDOW_CONTROL_MASK: u16 = 0x3F3F;

impl GbaIoRegisterBank {
    pub(crate) fn write_local_byte(
        &mut self,
        local_address: u16,
        value: u8,
    ) {
        match local_address {
            GBA_IO_REGISTER_BG0CNT_OFFSET | GBA_IO_REGISTER_BG1CNT_OFFSET => {
                self.write_masked_low_byte(local_address, value, GBA_IO_BG0_BG1_CONTROL_MASK);
            }
            local_address if local_address == GBA_IO_REGISTER_BG0CNT_OFFSET + 1 || local_address == GBA_IO_REGISTER_BG1CNT_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_BG0_BG1_CONTROL_MASK);
            }
            GBA_IO_REGISTER_BG2CNT_OFFSET | GBA_IO_REGISTER_BG3CNT_OFFSET => {
                self.write_masked_low_byte(local_address, value, GBA_IO_BG2_BG3_CONTROL_MASK);
            }
            local_address if local_address == GBA_IO_REGISTER_BG2CNT_OFFSET + 1 || local_address == GBA_IO_REGISTER_BG3CNT_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_BG2_BG3_CONTROL_MASK);
            }
            local_address if GbaBackgroundId::from_offset_register_offset(local_address & !1).is_some() => {
                if local_address & 0x1 == 0 {
                    self.write_masked_low_byte(local_address, value, GBA_IO_BG_OFFSET_MASK);
                } else {
                    self.write_masked_high_byte(local_address, value, GBA_IO_BG_OFFSET_MASK);
                }
            }
            GBA_IO_REGISTER_WININ_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_WINDOW_CONTROL_MASK),
            local_address if local_address == GBA_IO_REGISTER_WININ_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_WINDOW_CONTROL_MASK);
            }
            GBA_IO_REGISTER_WINOUT_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_WINDOW_CONTROL_MASK),
            local_address if local_address == GBA_IO_REGISTER_WINOUT_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_WINDOW_CONTROL_MASK);
            }
            GBA_IO_REGISTER_BLDCNT_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_BLEND_CONTROL_MASK),
            local_address if local_address == GBA_IO_REGISTER_BLDCNT_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_BLEND_CONTROL_MASK);
            }
            GBA_IO_REGISTER_BLDALPHA_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_BLEND_ALPHA_MASK),
            local_address if local_address == GBA_IO_REGISTER_BLDALPHA_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_BLEND_ALPHA_MASK);
            }
            GBA_IO_REGISTER_BLDY_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_BRIGHTNESS_COEFFICIENT_MASK),
            local_address if local_address == GBA_IO_REGISTER_BLDY_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_BRIGHTNESS_COEFFICIENT_MASK);
            }
            GBA_IO_REGISTER_DISPSTAT_OFFSET => {
                let preserved_status_bits = self.read_byte_unchecked(local_address) & 0x07;
                self.write_byte_unchecked(local_address, preserved_status_bits | (value & GBA_IO_DISPSTAT_CPU_WRITABLE_LOW_BYTE_MASK));
            }
            local_address if local_address == GBA_IO_REGISTER_DISPSTAT_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_DISPSTAT_MASK);
            }
            GBA_IO_REGISTER_VCOUNT_OFFSET => {}
            local_address if local_address == GBA_IO_REGISTER_VCOUNT_OFFSET + 1 => {}
            GBA_IO_REGISTER_KEYINPUT_OFFSET => {}
            local_address if local_address == GBA_IO_REGISTER_KEYINPUT_OFFSET + 1 => {}
            GBA_IO_REGISTER_KEYCNT_OFFSET => self.write_byte_unchecked(local_address, value),
            local_address if local_address == GBA_IO_REGISTER_KEYCNT_OFFSET + 1 => {
                self.write_byte_unchecked(local_address, value & high_byte_mask(GBA_IO_KEYCNT_MASK));
            }
            GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUND1CNT_LO_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUND1CNT_LO_MASK);
            }
            GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUND1CNT_HI_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUND1CNT_HI_MASK);
            }
            GBA_IO_REGISTER_SOUND1CNT_X_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUND1CNT_X_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUND1CNT_X_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUND1CNT_X_MASK);
            }
            GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUND2CNT_LO_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUND2CNT_LO_MASK);
            }
            GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUND2CNT_HI_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUND2CNT_HI_MASK);
            }
            GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUND3CNT_LO_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUND3CNT_LO_MASK);
            }
            GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUND3CNT_HI_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUND3CNT_HI_MASK);
            }
            GBA_IO_REGISTER_SOUND3CNT_X_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUND3CNT_X_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUND3CNT_X_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUND3CNT_X_MASK);
            }
            GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUND4CNT_LO_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUND4CNT_LO_MASK);
            }
            GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUND4CNT_HI_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUND4CNT_HI_MASK);
            }
            GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUNDCNT_LO_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUNDCNT_LO_MASK);
            }
            GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUNDCNT_HI_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUNDCNT_HI_MASK);
            }
            GBA_IO_REGISTER_SOUNDCNT_X_OFFSET => {
                let preserved_status_bits = self.read_byte_unchecked(local_address) & 0x0F;
                self.write_byte_unchecked(local_address, preserved_status_bits | (value & (GBA_IO_SOUNDCNT_X_MASK as u8)));
            }
            local_address if local_address == GBA_IO_REGISTER_SOUNDCNT_X_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUNDCNT_X_MASK);
            }
            GBA_IO_REGISTER_SOUNDBIAS_OFFSET => self.write_masked_low_byte(local_address, value, GBA_IO_SOUNDBIAS_MASK),
            local_address if local_address == GBA_IO_REGISTER_SOUNDBIAS_OFFSET + 1 => {
                self.write_masked_high_byte(local_address, value, GBA_IO_SOUNDBIAS_MASK);
            }
            GBA_IO_REGISTER_SIOCNT_OFFSET => self.write_byte_unchecked(local_address, value),
            local_address if local_address == GBA_IO_REGISTER_SIOCNT_OFFSET + 1 => {
                self.write_byte_unchecked(local_address, value & high_byte_mask(GBA_IO_SERIAL_CONTROL_MASK));
            }
            GBA_IO_REGISTER_RCNT_OFFSET => self.write_byte_unchecked(local_address, value),
            local_address if local_address == GBA_IO_REGISTER_RCNT_OFFSET + 1 => {
                self.write_byte_unchecked(local_address, value & high_byte_mask(GBA_IO_RCNT_MASK));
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
            GBA_IO_REGISTER_DMA0CNT_HI_OFFSET | GBA_IO_REGISTER_DMA1CNT_HI_OFFSET | GBA_IO_REGISTER_DMA2CNT_HI_OFFSET | GBA_IO_REGISTER_DMA3CNT_HI_OFFSET => {
                self.write_byte_unchecked(local_address, value & GBA_IO_DMA_CONTROL_LOW_BYTE_MASK);
            }
            local_address
                if local_address == GBA_IO_REGISTER_DMA0CNT_HI_OFFSET + 1
                    || local_address == GBA_IO_REGISTER_DMA1CNT_HI_OFFSET + 1
                    || local_address == GBA_IO_REGISTER_DMA2CNT_HI_OFFSET + 1
                    || local_address == GBA_IO_REGISTER_DMA3CNT_HI_OFFSET + 1 =>
            {
                let dma_high_byte_mask = if local_address == GBA_IO_REGISTER_DMA3CNT_HI_OFFSET + 1 {
                    GBA_IO_DMA3_CONTROL_HIGH_BYTE_MASK
                } else {
                    GBA_IO_DMA_CONTROL_HIGH_BYTE_MASK
                };
                self.write_byte_unchecked(local_address, value & dma_high_byte_mask);
            }
            GBA_IO_REGISTER_TM0CNT_HI_OFFSET | GBA_IO_REGISTER_TM1CNT_HI_OFFSET | GBA_IO_REGISTER_TM2CNT_HI_OFFSET | GBA_IO_REGISTER_TM3CNT_HI_OFFSET => {
                self.write_byte_unchecked(local_address, value & (GBA_IO_TIMER_CONTROL_MASK as u8));
            }
            local_address
                if local_address == GBA_IO_REGISTER_TM0CNT_HI_OFFSET + 1
                    || local_address == GBA_IO_REGISTER_TM1CNT_HI_OFFSET + 1
                    || local_address == GBA_IO_REGISTER_TM2CNT_HI_OFFSET + 1
                    || local_address == GBA_IO_REGISTER_TM3CNT_HI_OFFSET + 1 =>
            {
                self.write_byte_unchecked(local_address, high_byte_mask(GBA_IO_TIMER_CONTROL_MASK));
            }
            GBA_IO_REGISTER_IME_OFFSET => self.write_byte_unchecked(local_address, value & (GBA_IO_IME_MASK as u8)),
            local_address if local_address == GBA_IO_REGISTER_IME_OFFSET + 1 => {
                self.write_byte_unchecked(local_address, 0);
            }
            GBA_IO_REGISTER_POSTFLG_OFFSET => self.write_byte_unchecked(local_address, value & GBA_IO_POSTFLG_MASK),
            GBA_IO_REGISTER_HALTCNT_OFFSET => self.write_byte_unchecked(local_address, value & GBA_IO_HALTCNT_VISIBLE_MASK),
            _ => self.write_byte_unchecked(local_address, value),
        }
    }

    fn clear_flag_bits(
        &mut self,
        local_address: u16,
        value: u8,
    ) {
        let current_value = self.read_byte_unchecked(local_address);
        self.write_byte_unchecked(local_address, current_value & !value);
    }

    fn write_masked_high_byte(
        &mut self,
        local_address: u16,
        value: u8,
        mask: u16,
    ) {
        self.write_byte_unchecked(local_address, value & high_byte_mask(mask));
    }

    fn write_masked_low_byte(
        &mut self,
        local_address: u16,
        value: u8,
        mask: u16,
    ) {
        self.write_byte_unchecked(local_address, value & (mask as u8));
    }
}

fn high_byte_mask(mask: u16) -> u8 {
    (mask >> 8) as u8
}
