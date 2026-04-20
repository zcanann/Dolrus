use common_errors::DolrusError;
use emulation_gba_io::{
    GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET,
    GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GbaIoRegisterBank,
};

use crate::{GbaAudioBiasControl, GbaAudioDirectSoundChannelId, GbaAudioDirectSoundControl, GbaAudioEnableControl};

use super::GbaAudioController;

const MASTER_AUDIO_DISABLE_CLEARED_REGISTER_OFFSETS: [u16; 11] = [
    GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_X_OFFSET,
    GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND3CNT_X_OFFSET,
    GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET,
    GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET,
];
const SOUNDCNT_HI_DIRECT_SOUND_HIGH_BYTE_MASK: u16 = 0xFF00;

impl GbaAudioController {
    pub fn read_bias_control(
        &self,
        _register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaAudioBiasControl, DolrusError> {
        Ok(self.bias_control)
    }

    pub fn read_direct_sound_control(
        &self,
        _register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaAudioDirectSoundControl, DolrusError> {
        Ok(self.direct_sound_control)
    }

    pub fn read_enable_control(
        &self,
        _register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaAudioEnableControl, DolrusError> {
        Ok(GbaAudioEnableControl::new(
            self.enable_control.raw_value() | u16::from(self.active_psg_status_mask()),
        ))
    }

    pub fn write_bias_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        bias_control_value: u16,
    ) -> Result<GbaAudioBiasControl, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET), bias_control_value)?;
        self.bias_control = GbaAudioBiasControl::new(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET))?);
        Ok(self.bias_control)
    }

    pub fn write_direct_sound_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        direct_sound_control_value: u16,
    ) -> Result<GbaAudioDirectSoundControl, DolrusError> {
        let direct_sound_control = GbaAudioDirectSoundControl::new(direct_sound_control_value);
        for channel_id in GbaAudioDirectSoundChannelId::ALL {
            if direct_sound_control.reset_requested(channel_id) {
                self.direct_sound_channels[channel_id.index()].reset_queue();
            }
        }

        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), direct_sound_control_value)?;
        self.direct_sound_control = GbaAudioDirectSoundControl::new(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET))?);
        Ok(self.direct_sound_control)
    }

    pub fn write_enable_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        enable_control_value: u16,
    ) -> Result<GbaAudioEnableControl, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET), enable_control_value)?;
        self.enable_control = GbaAudioEnableControl::new(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_X_OFFSET))? & !0x000F);
        let enable_control = self.read_enable_control(register_bank)?;

        if !enable_control.master_enabled() {
            self.frame_sequencer.reset();
            self.sound1_square_channel_playback_state.reset();
            self.sound1_square_channel_runtime.reset();
            self.sound1_square_channel_sweep_state.reset();
            self.sound2_square_channel_playback_state.reset();
            self.sound2_square_channel_runtime.reset();
            self.sound4_noise_channel_playback_state.reset();
            self.sound4_noise_channel_runtime.reset();
            self.wave_channel_control.reset();
            self.wave_channel_playback_state.reset();
            self.wave_channel_runtime.reset();
            clear_master_audio_disable_visible_register_state(register_bank)?;
            self.direct_sound_control = GbaAudioDirectSoundControl::new(register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET))?);
        }

        self.synchronize_visible_enable_status(register_bank);
        self.synchronize_visible_wave_ram_window(register_bank)?;

        Ok(enable_control)
    }

    pub fn write_fifo_word(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        channel_id: GbaAudioDirectSoundChannelId,
        sample_word: u32,
    ) -> Result<u32, DolrusError> {
        let readback_word = self.direct_sound_channels[channel_id.index()].write_word(sample_word);
        let (lower_register_offset, upper_register_offset) = channel_id.fifo_register_offsets();

        register_bank.write_halfword(u32::from(lower_register_offset), readback_word as u16)?;
        register_bank.write_halfword(u32::from(upper_register_offset), (readback_word >> 16) as u16)?;

        Ok(readback_word)
    }
}

fn clear_master_audio_disable_visible_register_state(register_bank: &mut GbaIoRegisterBank) -> Result<(), DolrusError> {
    let preserved_direct_sound_high_byte =
        register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET))? & SOUNDCNT_HI_DIRECT_SOUND_HIGH_BYTE_MASK;

    for register_offset in MASTER_AUDIO_DISABLE_CLEARED_REGISTER_OFFSETS {
        register_bank.write_halfword(u32::from(register_offset), 0)?;
    }

    register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET), preserved_direct_sound_high_byte)?;

    Ok(())
}
