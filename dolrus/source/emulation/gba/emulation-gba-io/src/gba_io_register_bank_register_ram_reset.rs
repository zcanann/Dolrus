use crate::gba_io_register_bank::GbaIoRegisterBank;
use crate::{
    GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG0HOFS_OFFSET, GBA_IO_REGISTER_BG0VOFS_OFFSET, GBA_IO_REGISTER_BG1CNT_OFFSET,
    GBA_IO_REGISTER_BG1HOFS_OFFSET, GBA_IO_REGISTER_BG1VOFS_OFFSET, GBA_IO_REGISTER_BG2CNT_OFFSET, GBA_IO_REGISTER_BG2HOFS_OFFSET,
    GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_REGISTER_BG2PB_OFFSET, GBA_IO_REGISTER_BG2PC_OFFSET, GBA_IO_REGISTER_BG2PD_OFFSET, GBA_IO_REGISTER_BG2VOFS_OFFSET,
    GBA_IO_REGISTER_BG2X_HI_OFFSET, GBA_IO_REGISTER_BG2X_LO_OFFSET, GBA_IO_REGISTER_BG2Y_HI_OFFSET, GBA_IO_REGISTER_BG2Y_LO_OFFSET,
    GBA_IO_REGISTER_BG3CNT_OFFSET, GBA_IO_REGISTER_BG3HOFS_OFFSET, GBA_IO_REGISTER_BG3PA_OFFSET, GBA_IO_REGISTER_BG3PB_OFFSET, GBA_IO_REGISTER_BG3PC_OFFSET,
    GBA_IO_REGISTER_BG3PD_OFFSET, GBA_IO_REGISTER_BG3VOFS_OFFSET, GBA_IO_REGISTER_BG3X_HI_OFFSET, GBA_IO_REGISTER_BG3X_LO_OFFSET,
    GBA_IO_REGISTER_BG3Y_HI_OFFSET, GBA_IO_REGISTER_BG3Y_LO_OFFSET, GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_BLDCNT_OFFSET,
    GBA_IO_REGISTER_BLDY_OFFSET, GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_DMA0CNT_HI_OFFSET,
    GBA_IO_REGISTER_DMA0CNT_LO_OFFSET, GBA_IO_REGISTER_DMA0DAD_HI_OFFSET, GBA_IO_REGISTER_DMA0DAD_LO_OFFSET, GBA_IO_REGISTER_DMA0SAD_HI_OFFSET,
    GBA_IO_REGISTER_DMA0SAD_LO_OFFSET, GBA_IO_REGISTER_DMA1CNT_HI_OFFSET, GBA_IO_REGISTER_DMA1CNT_LO_OFFSET, GBA_IO_REGISTER_DMA1DAD_HI_OFFSET,
    GBA_IO_REGISTER_DMA1DAD_LO_OFFSET, GBA_IO_REGISTER_DMA1SAD_HI_OFFSET, GBA_IO_REGISTER_DMA1SAD_LO_OFFSET, GBA_IO_REGISTER_DMA2CNT_HI_OFFSET,
    GBA_IO_REGISTER_DMA2CNT_LO_OFFSET, GBA_IO_REGISTER_DMA2DAD_HI_OFFSET, GBA_IO_REGISTER_DMA2DAD_LO_OFFSET, GBA_IO_REGISTER_DMA2SAD_HI_OFFSET,
    GBA_IO_REGISTER_DMA2SAD_LO_OFFSET, GBA_IO_REGISTER_DMA3CNT_HI_OFFSET, GBA_IO_REGISTER_DMA3CNT_LO_OFFSET, GBA_IO_REGISTER_DMA3DAD_HI_OFFSET,
    GBA_IO_REGISTER_DMA3DAD_LO_OFFSET, GBA_IO_REGISTER_DMA3SAD_HI_OFFSET, GBA_IO_REGISTER_DMA3SAD_LO_OFFSET, GBA_IO_REGISTER_IE_OFFSET,
    GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET,
    GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_JOYCNT_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET,
    GBA_IO_REGISTER_MOSAIC_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET, GBA_IO_REGISTER_SIOMLT_SEND_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET,
    GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_TM0CNT_LO_OFFSET,
    GBA_IO_REGISTER_TM1CNT_HI_OFFSET, GBA_IO_REGISTER_TM1CNT_LO_OFFSET, GBA_IO_REGISTER_TM2CNT_HI_OFFSET, GBA_IO_REGISTER_TM2CNT_LO_OFFSET,
    GBA_IO_REGISTER_TM3CNT_HI_OFFSET, GBA_IO_REGISTER_TM3CNT_LO_OFFSET, GBA_IO_REGISTER_VCOUNT_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET,
    GBA_IO_REGISTER_WAVE_RAM0_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM1_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET,
    GBA_IO_REGISTER_WAVE_RAM2_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM3_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET,
    GBA_IO_REGISTER_WIN0H_OFFSET, GBA_IO_REGISTER_WIN0V_OFFSET, GBA_IO_REGISTER_WIN1H_OFFSET, GBA_IO_REGISTER_WIN1V_OFFSET, GBA_IO_REGISTER_WININ_OFFSET,
    GBA_IO_REGISTER_WINOUT_OFFSET,
};

const REGISTER_RAM_RESET_WORK_RAM_BIT: u8 = 0x01;
const REGISTER_RAM_RESET_INTERNAL_RAM_BIT: u8 = 0x02;
const REGISTER_RAM_RESET_PALETTE_RAM_BIT: u8 = 0x04;
const REGISTER_RAM_RESET_VRAM_BIT: u8 = 0x08;
const REGISTER_RAM_RESET_OAM_BIT: u8 = 0x10;
const REGISTER_RAM_RESET_SERIAL_BIT: u8 = 0x20;
const REGISTER_RAM_RESET_SOUND_BIT: u8 = 0x40;
const REGISTER_RAM_RESET_DISPLAY_AND_SYSTEM_BIT: u8 = 0x80;

const GBA_IO_DISPCNT_REGISTER_RAM_RESET_VALUE: u16 = 0x0080;
const GBA_IO_RCNT_REGISTER_RAM_RESET_VALUE: u16 = 0x8000;
const GBA_IO_SOUNDBIAS_REGISTER_RAM_RESET_VALUE: u16 = 0x0200;
const GBA_IO_AFFINE_IDENTITY_REGISTER_RAM_RESET_VALUE: u16 = 0x0100;

impl GbaIoRegisterBank {
    pub fn apply_register_ram_reset(
        &mut self,
        reset_flags: u8,
    ) {
        self.write_halfword_unchecked(GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_DISPCNT_REGISTER_RAM_RESET_VALUE);

        if reset_flags & REGISTER_RAM_RESET_SERIAL_BIT != 0 {
            self.write_halfword_unchecked(GBA_IO_REGISTER_SIOCNT_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_RCNT_REGISTER_RAM_RESET_VALUE);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SIOMLT_SEND_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_JOYCNT_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_JOYSTAT_OFFSET, 0);
        }

        if reset_flags & REGISTER_RAM_RESET_SOUND_BIT != 0 {
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_SOUNDBIAS_REGISTER_RAM_RESET_VALUE);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WAVE_RAM0_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WAVE_RAM1_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WAVE_RAM2_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WAVE_RAM3_HI_OFFSET, 0);
        }

        if reset_flags & REGISTER_RAM_RESET_DISPLAY_AND_SYSTEM_BIT != 0 {
            self.write_halfword_unchecked(GBA_IO_REGISTER_DISPSTAT_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_VCOUNT_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG0CNT_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG1CNT_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG2CNT_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG3CNT_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG0HOFS_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG0VOFS_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG1HOFS_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG1VOFS_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG2HOFS_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG2VOFS_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG3HOFS_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG3VOFS_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG2PA_OFFSET, GBA_IO_AFFINE_IDENTITY_REGISTER_RAM_RESET_VALUE);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG2PB_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG2PC_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG2PD_OFFSET, GBA_IO_AFFINE_IDENTITY_REGISTER_RAM_RESET_VALUE);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG2X_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG2X_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG2Y_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG2Y_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG3PA_OFFSET, GBA_IO_AFFINE_IDENTITY_REGISTER_RAM_RESET_VALUE);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG3PB_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG3PC_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG3PD_OFFSET, GBA_IO_AFFINE_IDENTITY_REGISTER_RAM_RESET_VALUE);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG3X_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG3X_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG3Y_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BG3Y_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WIN0H_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WIN1H_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WIN0V_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WIN1V_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WININ_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WINOUT_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_MOSAIC_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BLDCNT_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BLDALPHA_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_BLDY_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA0SAD_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA0SAD_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA0DAD_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA0DAD_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA0CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA0CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA1SAD_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA1SAD_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA1DAD_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA1DAD_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA1CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA1CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA2SAD_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA2SAD_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA2DAD_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA2DAD_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA2CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA2CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA3SAD_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA3SAD_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA3DAD_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA3DAD_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA3CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_DMA3CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_TM0CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_TM0CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_TM1CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_TM1CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_TM2CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_TM2CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_TM3CNT_LO_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_TM3CNT_HI_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_IE_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_IF_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_WAITCNT_OFFSET, 0);
            self.write_halfword_unchecked(GBA_IO_REGISTER_IME_OFFSET, 0);
        }
    }

    pub const fn register_ram_reset_clears_work_ram(reset_flags: u8) -> bool {
        reset_flags & REGISTER_RAM_RESET_WORK_RAM_BIT != 0
    }

    pub const fn register_ram_reset_clears_internal_ram(reset_flags: u8) -> bool {
        reset_flags & REGISTER_RAM_RESET_INTERNAL_RAM_BIT != 0
    }

    pub const fn register_ram_reset_clears_palette_ram(reset_flags: u8) -> bool {
        reset_flags & REGISTER_RAM_RESET_PALETTE_RAM_BIT != 0
    }

    pub const fn register_ram_reset_clears_vram(reset_flags: u8) -> bool {
        reset_flags & REGISTER_RAM_RESET_VRAM_BIT != 0
    }

    pub const fn register_ram_reset_clears_oam(reset_flags: u8) -> bool {
        reset_flags & REGISTER_RAM_RESET_OAM_BIT != 0
    }

    pub const fn register_ram_reset_resets_serial_state(reset_flags: u8) -> bool {
        reset_flags & REGISTER_RAM_RESET_SERIAL_BIT != 0
    }

    pub const fn register_ram_reset_resets_sound_state(reset_flags: u8) -> bool {
        reset_flags & REGISTER_RAM_RESET_SOUND_BIT != 0
    }

    pub const fn register_ram_reset_resets_display_and_system_state(reset_flags: u8) -> bool {
        reset_flags & REGISTER_RAM_RESET_DISPLAY_AND_SYSTEM_BIT != 0
    }
}
