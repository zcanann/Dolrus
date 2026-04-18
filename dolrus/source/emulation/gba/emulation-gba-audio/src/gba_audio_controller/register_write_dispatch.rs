use common_errors::DolrusError;
use emulation_gba_io::{
    GBA_IO_REGISTER_FIFO_A_HI_OFFSET, GBA_IO_REGISTER_FIFO_A_LO_OFFSET, GBA_IO_REGISTER_FIFO_B_HI_OFFSET, GBA_IO_REGISTER_FIFO_B_LO_OFFSET,
    GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET,
    GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET, GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_WAVE_RAM0_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET,
    GBA_IO_REGISTER_WAVE_RAM1_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM2_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET,
    GBA_IO_REGISTER_WAVE_RAM3_HI_OFFSET, GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET, GbaIoRegisterBank,
};

use crate::GbaAudioDirectSoundChannelId;

use super::GbaAudioController;

impl GbaAudioController {
    pub fn write_mmio_byte(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        value: u8,
    ) -> Result<(), DolrusError> {
        if self.ignore_write_while_master_audio_is_disabled(register_bank, register_offset)? {
            return Ok(());
        }

        match register_offset {
            offset if offset == GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET + 1 => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET), visible_control_value)?;
                let next_control_value = u16::from(self.sound1_square_channel_playback_state.control_low_byte()) | (u16::from(value) << 8);
                self.sound1_square_channel_playback_state
                    .apply_control_low(next_control_value);
                self.sound1_square_channel_runtime
                    .handle_control_low_write(self.sound1_square_channel_playback_state);
                self.synchronize_visible_enable_status(register_bank);
                Ok(())
            }
            GBA_IO_REGISTER_SOUND1CNT_X_OFFSET => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET), visible_control_value)?;
                let next_control_value = (self.sound1_square_channel_playback_state.rate() & 0x0700)
                    | if self
                        .sound1_square_channel_playback_state
                        .stop_on_length_expiration()
                    {
                        0x4000
                    } else {
                        0
                    }
                    | u16::from(value);
                let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
                let restart_requested = self.sound1_square_channel_playback_state.apply_control_high(
                    next_control_value,
                    master_enabled,
                    self.frame_sequencer.immediate_length_clock_on_length_enable(),
                );
                if restart_requested {
                    self.sound1_square_channel_sweep_state
                        .handle_restart(&mut self.sound1_square_channel_playback_state);
                }
                self.sound1_square_channel_runtime
                    .handle_control_high_write(self.sound1_square_channel_playback_state, restart_requested);
                self.synchronize_visible_enable_status(register_bank);
                Ok(())
            }
            offset if offset == GBA_IO_REGISTER_SOUND1CNT_X_OFFSET + 1 => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET), visible_control_value)?;
                let next_control_value = (self.sound1_square_channel_playback_state.rate() & 0x00FF) | (u16::from(value) << 8);
                let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
                let restart_requested = self.sound1_square_channel_playback_state.apply_control_high(
                    next_control_value,
                    master_enabled,
                    self.frame_sequencer.immediate_length_clock_on_length_enable(),
                );
                if restart_requested {
                    self.sound1_square_channel_sweep_state
                        .handle_restart(&mut self.sound1_square_channel_playback_state);
                }
                self.sound1_square_channel_runtime
                    .handle_control_high_write(self.sound1_square_channel_playback_state, restart_requested);
                self.synchronize_visible_enable_status(register_bank);
                Ok(())
            }
            offset if offset == GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET + 1 => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET), visible_control_value)?;
                let next_control_value = u16::from(self.sound2_square_channel_playback_state.control_low_byte()) | (u16::from(value) << 8);
                self.sound2_square_channel_playback_state
                    .apply_control_low(next_control_value);
                self.sound2_square_channel_runtime
                    .handle_control_low_write(self.sound2_square_channel_playback_state);
                self.synchronize_visible_enable_status(register_bank);
                Ok(())
            }
            GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET), visible_control_value)?;
                let next_control_value = (self.sound2_square_channel_playback_state.rate() & 0x0700)
                    | if self
                        .sound2_square_channel_playback_state
                        .stop_on_length_expiration()
                    {
                        0x4000
                    } else {
                        0
                    }
                    | u16::from(value);
                let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
                let restart_requested = self.sound2_square_channel_playback_state.apply_control_high(
                    next_control_value,
                    master_enabled,
                    self.frame_sequencer.immediate_length_clock_on_length_enable(),
                );
                self.sound2_square_channel_runtime
                    .handle_control_high_write(self.sound2_square_channel_playback_state, restart_requested);
                self.synchronize_visible_enable_status(register_bank);
                Ok(())
            }
            offset if offset == GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET + 1 => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET), visible_control_value)?;
                let next_control_value = (self.sound2_square_channel_playback_state.rate() & 0x00FF) | (u16::from(value) << 8);
                let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
                let restart_requested = self.sound2_square_channel_playback_state.apply_control_high(
                    next_control_value,
                    master_enabled,
                    self.frame_sequencer.immediate_length_clock_on_length_enable(),
                );
                self.sound2_square_channel_runtime
                    .handle_control_high_write(self.sound2_square_channel_playback_state, restart_requested);
                self.synchronize_visible_enable_status(register_bank);
                Ok(())
            }
            GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET), visible_control_value)?;
                self.wave_channel_playback_state
                    .apply_control_high(u16::from(value));
                Ok(())
            }
            offset if offset == GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET + 1 => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET), visible_control_value)?;
                let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET))?;
                self.wave_channel_control
                    .apply_control_high(stored_control_value);
                Ok(())
            }
            GBA_IO_REGISTER_SOUND3CNT_X_OFFSET => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET), visible_control_value)?;
                let next_control_value = (self.wave_channel_playback_state.rate() & 0x0700)
                    | if self.wave_channel_playback_state.stop_on_length_expiration() {
                        0x4000
                    } else {
                        0
                    }
                    | u16::from(value);
                let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
                self.wave_channel_playback_state.apply_control_x(
                    next_control_value,
                    master_enabled,
                    self.frame_sequencer.immediate_length_clock_on_length_enable(),
                );
                Ok(())
            }
            offset if offset == GBA_IO_REGISTER_SOUND3CNT_X_OFFSET + 1 => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET), visible_control_value)?;
                let next_control_value = (self.wave_channel_playback_state.rate() & 0x00FF) | (u16::from(value) << 8);
                let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
                self.wave_channel_playback_state.apply_control_x(
                    next_control_value,
                    master_enabled,
                    self.frame_sequencer.immediate_length_clock_on_length_enable(),
                );
                self.wave_channel_runtime
                    .handle_control_x_write(next_control_value, self.wave_channel_playback_state);
                self.synchronize_visible_enable_status(register_bank);
                Ok(())
            }
            GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET), visible_control_value)?;
                let next_control_value = u16::from(value) | (u16::from(self.sound4_noise_channel_playback_state.control_low_high_byte()) << 8);
                self.sound4_noise_channel_playback_state
                    .apply_control_low(next_control_value);
                self.sound4_noise_channel_runtime
                    .handle_control_low_write(self.sound4_noise_channel_playback_state);
                self.synchronize_visible_enable_status(register_bank);
                Ok(())
            }
            offset if offset == GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET + 1 => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET), visible_control_value)?;
                let next_control_value = u16::from(self.sound4_noise_channel_playback_state.length_register_value()) | (u16::from(value) << 8);
                self.sound4_noise_channel_playback_state
                    .apply_control_low(next_control_value);
                self.sound4_noise_channel_runtime
                    .handle_control_low_write(self.sound4_noise_channel_playback_state);
                self.synchronize_visible_enable_status(register_bank);
                Ok(())
            }
            GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET), visible_control_value)?;
                let next_control_value = u16::from(value)
                    | if self
                        .sound4_noise_channel_playback_state
                        .stop_on_length_expiration()
                    {
                        0x4000
                    } else {
                        0
                    };
                let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
                let restart_requested = self.sound4_noise_channel_playback_state.apply_control_high(
                    next_control_value,
                    master_enabled,
                    self.frame_sequencer.immediate_length_clock_on_length_enable(),
                );
                self.sound4_noise_channel_runtime
                    .handle_control_high_write(self.sound4_noise_channel_playback_state, restart_requested);
                self.synchronize_visible_enable_status(register_bank);
                Ok(())
            }
            offset if offset == GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET + 1 => {
                let visible_control_value = compose_halfword_after_byte_write(register_bank, GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, register_offset, value)?;
                register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET), visible_control_value)?;
                let next_control_value = u16::from(self.sound4_noise_channel_playback_state.control_high_low_byte()) | (u16::from(value) << 8);
                let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
                let restart_requested = self.sound4_noise_channel_playback_state.apply_control_high(
                    next_control_value,
                    master_enabled,
                    self.frame_sequencer.immediate_length_clock_on_length_enable(),
                );
                self.sound4_noise_channel_runtime
                    .handle_control_high_write(self.sound4_noise_channel_playback_state, restart_requested);
                self.synchronize_visible_enable_status(register_bank);
                Ok(())
            }
            _ => {
                let aligned_register_offset = register_offset & !1;
                let current_halfword = register_bank.read_halfword(u32::from(aligned_register_offset))?;
                let next_halfword = if register_offset & 0x1 == 0 {
                    (current_halfword & 0xFF00) | u16::from(value)
                } else {
                    (current_halfword & 0x00FF) | (u16::from(value) << 8)
                };
                self.write_mmio_halfword(register_bank, aligned_register_offset, next_halfword)
            }
        }
    }

    pub fn write_mmio_halfword(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        value: u16,
    ) -> Result<(), DolrusError> {
        if self.ignore_write_while_master_audio_is_disabled(register_bank, register_offset)? {
            return Ok(());
        }

        match register_offset {
            GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET => self
                .write_sound1_sweep_control(register_bank, value)
                .map(|_| ()),
            GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET => self.write_sound1_control_high(register_bank, value).map(|_| ()),
            GBA_IO_REGISTER_SOUND1CNT_X_OFFSET => self.write_sound1_control_x(register_bank, value).map(|_| ()),
            GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET => self.write_sound2_control_low(register_bank, value).map(|_| ()),
            GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET => self.write_sound2_control_high(register_bank, value).map(|_| ()),
            GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET => self
                .write_wave_channel_control_low(register_bank, value)
                .map(|_| ()),
            GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET => self
                .write_wave_channel_control_high(register_bank, value)
                .map(|_| ()),
            GBA_IO_REGISTER_SOUND3CNT_X_OFFSET => self
                .write_wave_channel_control_x(register_bank, value)
                .map(|_| ()),
            GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET => self.write_sound4_control_low(register_bank, value).map(|_| ()),
            GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET => self.write_sound4_control_high(register_bank, value).map(|_| ()),
            offset if is_passthrough_audio_control_register_offset(offset) => register_bank.write_halfword(u32::from(offset), value),
            GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET => self
                .write_direct_sound_control(register_bank, value)
                .map(|_| ()),
            GBA_IO_REGISTER_SOUNDCNT_X_OFFSET => self.write_enable_control(register_bank, value).map(|_| ()),
            GBA_IO_REGISTER_SOUNDBIAS_OFFSET => self.write_bias_control(register_bank, value).map(|_| ()),
            offset if is_wave_ram_halfword_register_offset(offset) => {
                let (word_index, lower_register_offset, upper_register_offset) = wave_ram_window_for_register_offset(register_offset).ok_or_else(|| {
                    DolrusError::new(format!(
                        "GBA audio Wave RAM halfword register offset 0x{register_offset:04X} does not map to a Wave RAM word"
                    ))
                })?;
                let next_wave_ram_word =
                    compose_register_word_after_halfword_write(register_bank, lower_register_offset, upper_register_offset, register_offset, value)?;
                self.write_wave_ram_word(register_bank, word_index, next_wave_ram_word)
            }
            _ => {
                let channel_id = fifo_channel_id_for_register_offset(register_offset).ok_or_else(|| {
                    DolrusError::new(format!(
                        "GBA audio MMIO halfword register offset 0x{register_offset:04X} is not owned by the audio controller"
                    ))
                })?;
                let next_fifo_word = compose_fifo_word_after_halfword_write(register_bank, channel_id, register_offset, value)?;
                self.write_fifo_word(register_bank, channel_id, next_fifo_word)
                    .map(|_| ())
            }
        }
    }

    pub fn write_mmio_word(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        value: u32,
    ) -> Result<(), DolrusError> {
        match register_offset {
            GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET
            | GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET => {
                let word_index = wave_ram_word_index_for_lower_offset(register_offset).ok_or_else(|| {
                    DolrusError::new(format!(
                        "GBA audio Wave RAM word register offset 0x{register_offset:04X} is not owned by the audio controller"
                    ))
                })?;
                self.write_wave_ram_word(register_bank, word_index, value)
            }
            GBA_IO_REGISTER_FIFO_A_LO_OFFSET | GBA_IO_REGISTER_FIFO_B_LO_OFFSET => {
                let channel_id = if register_offset == GBA_IO_REGISTER_FIFO_A_LO_OFFSET {
                    GbaAudioDirectSoundChannelId::ChannelA
                } else {
                    GbaAudioDirectSoundChannelId::ChannelB
                };
                self.write_fifo_word(register_bank, channel_id, value)
                    .map(|_| ())
            }
            _ => Err(DolrusError::new(format!(
                "GBA audio MMIO word register offset 0x{register_offset:04X} is not owned by the audio controller"
            ))),
        }
    }

    fn ignore_write_while_master_audio_is_disabled(
        &self,
        register_bank: &GbaIoRegisterBank,
        register_offset: u16,
    ) -> Result<bool, DolrusError> {
        Ok(!self.read_enable_control(register_bank)?.master_enabled() && write_is_ignored_while_master_audio_is_disabled(register_offset))
    }
}

fn compose_fifo_word_after_halfword_write(
    register_bank: &GbaIoRegisterBank,
    channel_id: GbaAudioDirectSoundChannelId,
    register_offset: u16,
    value: u16,
) -> Result<u32, DolrusError> {
    let (lower_register_offset, upper_register_offset) = channel_id.fifo_register_offsets();
    let current_word = read_register_word(register_bank, lower_register_offset, upper_register_offset)?;

    match register_offset {
        offset if offset == lower_register_offset => Ok((current_word & 0xFFFF_0000) | u32::from(value)),
        offset if offset == upper_register_offset => Ok((current_word & 0x0000_FFFF) | (u32::from(value) << 16)),
        _ => Err(DolrusError::new(format!(
            "GBA audio FIFO register pair 0x{lower_register_offset:04X}/0x{upper_register_offset:04X} does not contain halfword offset 0x{register_offset:04X}"
        ))),
    }
}

fn wave_ram_window_for_register_offset(register_offset: u16) -> Option<(usize, u16, u16)> {
    match register_offset {
        GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET | GBA_IO_REGISTER_WAVE_RAM0_HI_OFFSET => {
            Some((0, GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM0_HI_OFFSET))
        }
        GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET | GBA_IO_REGISTER_WAVE_RAM1_HI_OFFSET => {
            Some((1, GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM1_HI_OFFSET))
        }
        GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET | GBA_IO_REGISTER_WAVE_RAM2_HI_OFFSET => {
            Some((2, GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM2_HI_OFFSET))
        }
        GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET | GBA_IO_REGISTER_WAVE_RAM3_HI_OFFSET => {
            Some((3, GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM3_HI_OFFSET))
        }
        _ => None,
    }
}

fn wave_ram_word_index_for_lower_offset(register_offset: u16) -> Option<usize> {
    match register_offset {
        GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET => Some(0),
        GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET => Some(1),
        GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET => Some(2),
        GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET => Some(3),
        _ => None,
    }
}

fn is_wave_ram_halfword_register_offset(register_offset: u16) -> bool {
    wave_ram_window_for_register_offset(register_offset).is_some()
}

fn fifo_channel_id_for_register_offset(register_offset: u16) -> Option<GbaAudioDirectSoundChannelId> {
    match register_offset {
        GBA_IO_REGISTER_FIFO_A_LO_OFFSET | GBA_IO_REGISTER_FIFO_A_HI_OFFSET => Some(GbaAudioDirectSoundChannelId::ChannelA),
        GBA_IO_REGISTER_FIFO_B_LO_OFFSET | GBA_IO_REGISTER_FIFO_B_HI_OFFSET => Some(GbaAudioDirectSoundChannelId::ChannelB),
        _ => None,
    }
}

fn is_passthrough_audio_control_register_offset(register_offset: u16) -> bool {
    matches!(register_offset, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET)
}

fn write_is_ignored_while_master_audio_is_disabled(register_offset: u16) -> bool {
    (GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET..=GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET).contains(&register_offset)
}

fn read_register_word(
    register_bank: &GbaIoRegisterBank,
    lower_register_offset: u16,
    upper_register_offset: u16,
) -> Result<u32, DolrusError> {
    let lower_halfword = register_bank.read_halfword(u32::from(lower_register_offset))?;
    let upper_halfword = register_bank.read_halfword(u32::from(upper_register_offset))?;

    Ok(u32::from(lower_halfword) | (u32::from(upper_halfword) << 16))
}

fn compose_register_word_after_halfword_write(
    register_bank: &GbaIoRegisterBank,
    lower_register_offset: u16,
    upper_register_offset: u16,
    register_offset: u16,
    value: u16,
) -> Result<u32, DolrusError> {
    let current_word = read_register_word(register_bank, lower_register_offset, upper_register_offset)?;

    match register_offset {
        offset if offset == lower_register_offset => Ok((current_word & 0xFFFF_0000) | u32::from(value)),
        offset if offset == upper_register_offset => Ok((current_word & 0x0000_FFFF) | (u32::from(value) << 16)),
        _ => Err(DolrusError::new(format!(
            "GBA audio register pair 0x{lower_register_offset:04X}/0x{upper_register_offset:04X} does not contain halfword offset 0x{register_offset:04X}"
        ))),
    }
}

fn compose_halfword_after_byte_write(
    register_bank: &GbaIoRegisterBank,
    aligned_register_offset: u16,
    register_offset: u16,
    value: u8,
) -> Result<u16, DolrusError> {
    let current_halfword = register_bank.read_halfword(u32::from(aligned_register_offset))?;

    if register_offset & 0x1 == 0 {
        Ok((current_halfword & 0xFF00) | u16::from(value))
    } else {
        Ok((current_halfword & 0x00FF) | (u16::from(value) << 8))
    }
}
