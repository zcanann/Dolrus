const GBA_AUDIO_SOUND3CNT_LO_BANK_SELECT_BIT: u16 = 0x0040;
const GBA_AUDIO_SOUND3CNT_LO_WAVE_DIMENSION_BIT: u16 = 0x0020;
const GBA_AUDIO_SOUND3CNT_HI_OUTPUT_LEVEL_SHIFT: u16 = 13;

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

    pub(crate) fn accessible_wave_ram_bank_index(
        &self,
        master_enabled: bool,
    ) -> usize {
        if !master_enabled {
            return 1;
        }

        self.selected_bank_index ^ 1
    }
}
