use common_errors::DolrusError;
use emulation_gba_io::{
    GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND1CNT_X_OFFSET, GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET, GBA_IO_REGISTER_SOUND3CNT_X_OFFSET,
    GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET, GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET, GbaIoRegisterBank,
};

#[cfg(test)]
use crate::{
    GbaAudioNoiseChannelPlaybackState, GbaAudioNoiseChannelRuntime, GbaAudioSquareChannelPlaybackState, GbaAudioSquareChannelRuntime,
    GbaAudioSquareChannelSweepState, GbaAudioWaveChannelPlaybackState, GbaAudioWaveChannelRuntime,
};

use super::GbaAudioController;

impl GbaAudioController {
    pub(crate) fn write_sound2_control_low(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND2CNT_LO_OFFSET))?;
        self.sound2_square_channel_playback_state
            .apply_control_low(control_value);
        self.sound2_square_channel_runtime
            .handle_control_low_write(self.sound2_square_channel_playback_state);
        self.synchronize_visible_enable_status(register_bank);

        Ok(stored_control_value)
    }

    pub(crate) fn write_sound1_sweep_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_LO_OFFSET))?;
        self.sound1_square_channel_sweep_state
            .apply_control(control_value, &mut self.sound1_square_channel_playback_state);
        self.sound1_square_channel_runtime
            .handle_playback_state_change(self.sound1_square_channel_playback_state);
        self.synchronize_visible_enable_status(register_bank);

        Ok(stored_control_value)
    }

    pub(crate) fn write_sound1_control_high(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_HI_OFFSET))?;
        self.sound1_square_channel_playback_state
            .apply_control_low(control_value);
        self.sound1_square_channel_runtime
            .handle_control_low_write(self.sound1_square_channel_playback_state);
        self.synchronize_visible_enable_status(register_bank);

        Ok(stored_control_value)
    }

    pub(crate) fn write_sound1_control_x(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND1CNT_X_OFFSET))?;
        let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
        let restart_requested = self.sound1_square_channel_playback_state.apply_control_high(
            control_value,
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

        Ok(stored_control_value)
    }

    pub(crate) fn write_sound2_control_high(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND2CNT_HI_OFFSET))?;
        let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
        let restart_requested = self.sound2_square_channel_playback_state.apply_control_high(
            control_value,
            master_enabled,
            self.frame_sequencer.immediate_length_clock_on_length_enable(),
        );
        self.sound2_square_channel_runtime
            .handle_control_high_write(self.sound2_square_channel_playback_state, restart_requested);
        self.synchronize_visible_enable_status(register_bank);

        Ok(stored_control_value)
    }

    pub(crate) fn write_sound4_control_low(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_LO_OFFSET))?;
        self.sound4_noise_channel_playback_state
            .apply_control_low(control_value);
        self.sound4_noise_channel_runtime
            .handle_control_low_write(self.sound4_noise_channel_playback_state);
        self.synchronize_visible_enable_status(register_bank);

        Ok(stored_control_value)
    }

    pub(crate) fn write_sound4_control_high(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND4CNT_HI_OFFSET))?;
        let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
        let restart_requested = self.sound4_noise_channel_playback_state.apply_control_high(
            control_value,
            master_enabled,
            self.frame_sequencer.immediate_length_clock_on_length_enable(),
        );
        self.sound4_noise_channel_runtime
            .handle_control_high_write(self.sound4_noise_channel_playback_state, restart_requested);
        self.synchronize_visible_enable_status(register_bank);

        Ok(stored_control_value)
    }

    pub(crate) fn write_wave_channel_control_low(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_LO_OFFSET))?;
        self.wave_channel_control
            .apply_control_low(stored_control_value);
        self.wave_channel_playback_state
            .apply_control_low(stored_control_value);
        self.wave_channel_runtime
            .handle_control_low_write(self.wave_channel_playback_state);
        self.synchronize_visible_enable_status(register_bank);
        self.synchronize_visible_wave_ram_window(register_bank)?;

        Ok(stored_control_value)
    }

    pub(crate) fn write_wave_channel_control_high(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_HI_OFFSET))?;
        self.wave_channel_control
            .apply_control_high(stored_control_value);
        self.wave_channel_playback_state
            .apply_control_high(control_value);

        Ok(stored_control_value)
    }

    pub(crate) fn write_wave_channel_control_x(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET), control_value)?;
        let stored_control_value = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUND3CNT_X_OFFSET))?;
        let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
        self.wave_channel_playback_state
            .apply_control_x(control_value, master_enabled, self.frame_sequencer.immediate_length_clock_on_length_enable());
        self.wave_channel_runtime
            .handle_control_x_write(control_value, self.wave_channel_playback_state);
        self.synchronize_visible_enable_status(register_bank);

        Ok(stored_control_value)
    }

    pub(crate) fn write_wave_ram_word(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        word_index: usize,
        value: u32,
    ) -> Result<(), DolrusError> {
        let accessible_bank_index = self.visible_wave_ram_bank_index(register_bank)?;
        self.wave_ram
            .write_visible_word(register_bank, accessible_bank_index, word_index, value)
    }

    pub const fn wave_channel_output_sample(&self) -> u8 {
        self.wave_channel_runtime.current_sample()
    }

    #[cfg(test)]
    pub(crate) const fn sound1_square_channel_output_sample(&self) -> u8 {
        self.sound1_square_channel_runtime.current_sample()
    }

    #[cfg(test)]
    pub(crate) const fn sound1_square_channel_playback_state(&self) -> GbaAudioSquareChannelPlaybackState {
        self.sound1_square_channel_playback_state
    }

    #[cfg(test)]
    pub(crate) const fn sound1_square_channel_runtime(&self) -> GbaAudioSquareChannelRuntime {
        self.sound1_square_channel_runtime
    }

    #[cfg(test)]
    pub(crate) const fn sound1_square_channel_sweep_state(&self) -> GbaAudioSquareChannelSweepState {
        self.sound1_square_channel_sweep_state
    }

    #[cfg(test)]
    pub(crate) const fn sound2_square_channel_output_sample(&self) -> u8 {
        self.sound2_square_channel_runtime.current_sample()
    }

    #[cfg(test)]
    pub(crate) const fn sound2_square_channel_playback_state(&self) -> GbaAudioSquareChannelPlaybackState {
        self.sound2_square_channel_playback_state
    }

    #[cfg(test)]
    pub(crate) const fn sound2_square_channel_runtime(&self) -> GbaAudioSquareChannelRuntime {
        self.sound2_square_channel_runtime
    }

    #[cfg(test)]
    pub(crate) const fn sound4_noise_channel_output_sample(&self) -> u8 {
        self.sound4_noise_channel_runtime.current_sample()
    }

    #[cfg(test)]
    pub(crate) const fn sound4_noise_channel_playback_state(&self) -> GbaAudioNoiseChannelPlaybackState {
        self.sound4_noise_channel_playback_state
    }

    #[cfg(test)]
    pub(crate) const fn sound4_noise_channel_runtime(&self) -> GbaAudioNoiseChannelRuntime {
        self.sound4_noise_channel_runtime
    }

    #[cfg(test)]
    pub(crate) const fn wave_channel_playback_state(&self) -> GbaAudioWaveChannelPlaybackState {
        self.wave_channel_playback_state
    }

    #[cfg(test)]
    pub(crate) const fn wave_channel_runtime(&self) -> GbaAudioWaveChannelRuntime {
        self.wave_channel_runtime
    }

    fn visible_wave_ram_bank_index(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<usize, DolrusError> {
        let master_enabled = self.read_enable_control(register_bank)?.master_enabled();
        Ok(self
            .wave_channel_control
            .accessible_wave_ram_bank_index(master_enabled))
    }

    pub(super) fn synchronize_visible_wave_ram_window(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) -> Result<(), DolrusError> {
        let accessible_bank_index = self.visible_wave_ram_bank_index(register_bank)?;
        self.wave_ram
            .synchronize_visible_window(register_bank, accessible_bank_index)
    }

    pub(super) fn synchronize_visible_enable_status(
        &self,
        register_bank: &mut GbaIoRegisterBank,
    ) {
        register_bank.set_sound_enable_status_mask(self.active_psg_status_mask());
    }
}
