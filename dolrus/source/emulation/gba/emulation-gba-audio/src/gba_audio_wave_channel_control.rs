const GBA_AUDIO_SOUND3CNT_LO_BANK_SELECT_BIT: u16 = 0x0040;
const GBA_AUDIO_SOUND3CNT_LO_WAVE_DIMENSION_BIT: u16 = 0x0020;
const GBA_AUDIO_SOUND3CNT_HI_OUTPUT_LEVEL_SHIFT: u16 = 13;
const GBA_AUDIO_WAVE_CHANNEL_BANK_SAMPLE_COUNT: u8 = 32;
const GBA_AUDIO_WAVE_CHANNEL_DOUBLE_BANK_SAMPLE_COUNT: u8 = 64;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaAudioWaveChannelControl {
    output_level: u8,
    selected_bank_index: usize,
    wave_dimension_is_sixty_four_samples: bool,
}

impl GbaAudioWaveChannelControl {
    pub(crate) fn apply_control_low(
        &mut self,
        raw_value: u16,
    ) {
        self.selected_bank_index = usize::from(((raw_value & GBA_AUDIO_SOUND3CNT_LO_BANK_SELECT_BIT) != 0) as u8);
        self.wave_dimension_is_sixty_four_samples = raw_value & GBA_AUDIO_SOUND3CNT_LO_WAVE_DIMENSION_BIT != 0;
    }

    pub(crate) fn apply_control_high(
        &mut self,
        raw_value: u16,
    ) {
        self.output_level = ((raw_value >> GBA_AUDIO_SOUND3CNT_HI_OUTPUT_LEVEL_SHIFT) & 0x7) as u8;
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn advance_sample_index(
        self,
        current_sample_index: u8,
    ) -> u8 {
        (current_sample_index + 1) % self.sample_count()
    }

    pub(crate) fn accessible_wave_ram_bank_index(
        &self,
        master_enabled: bool,
    ) -> usize {
        if !master_enabled {
            return 1;
        }

        self.selected_bank_index ^ 1
    }

    pub(crate) fn output_sample(
        self,
        wave_ram: &crate::GbaAudioWaveRam,
        sample_index: u8,
    ) -> Result<u8, common_errors::DolrusError> {
        let raw_sample = if self.wave_dimension_is_sixty_four_samples {
            let bank_index = usize::from(sample_index / GBA_AUDIO_WAVE_CHANNEL_BANK_SAMPLE_COUNT);
            let bank_sample_index = sample_index % GBA_AUDIO_WAVE_CHANNEL_BANK_SAMPLE_COUNT;
            wave_ram.read_sample(bank_index, bank_sample_index)?
        } else {
            wave_ram.read_sample(self.selected_bank_index, sample_index)?
        };

        Ok(match self.output_level {
            0 => 0,
            1 => raw_sample,
            2 => raw_sample >> 1,
            3 => raw_sample >> 2,
            _ => (raw_sample * 3) >> 2,
        })
    }

    const fn sample_count(self) -> u8 {
        if self.wave_dimension_is_sixty_four_samples {
            GBA_AUDIO_WAVE_CHANNEL_DOUBLE_BANK_SAMPLE_COUNT
        } else {
            GBA_AUDIO_WAVE_CHANNEL_BANK_SAMPLE_COUNT
        }
    }
}
