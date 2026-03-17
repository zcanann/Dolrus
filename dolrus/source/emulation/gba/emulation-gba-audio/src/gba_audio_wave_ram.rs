use common_errors::DolrusError;
use emulation_gba_io::{
    GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET, GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET,
    GbaIoRegisterBank,
};

const GBA_AUDIO_WAVE_RAM_BANK_COUNT: usize = 2;
const GBA_AUDIO_WAVE_RAM_WORD_COUNT_PER_BANK: usize = 4;
const GBA_AUDIO_WAVE_RAM_LOWER_REGISTER_OFFSETS: [u16; GBA_AUDIO_WAVE_RAM_WORD_COUNT_PER_BANK] = [
    GBA_IO_REGISTER_WAVE_RAM0_LO_OFFSET,
    GBA_IO_REGISTER_WAVE_RAM1_LO_OFFSET,
    GBA_IO_REGISTER_WAVE_RAM2_LO_OFFSET,
    GBA_IO_REGISTER_WAVE_RAM3_LO_OFFSET,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaAudioWaveRam {
    bank_words: [[u32; GBA_AUDIO_WAVE_RAM_WORD_COUNT_PER_BANK]; GBA_AUDIO_WAVE_RAM_BANK_COUNT],
}

impl Default for GbaAudioWaveRam {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaAudioWaveRam {
    pub(crate) fn new() -> Self {
        Self {
            bank_words: [[0; GBA_AUDIO_WAVE_RAM_WORD_COUNT_PER_BANK]; GBA_AUDIO_WAVE_RAM_BANK_COUNT],
        }
    }

    pub(crate) fn write_visible_word(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        accessible_bank_index: usize,
        word_index: usize,
        value: u32,
    ) -> Result<(), DolrusError> {
        checked_bank_index(accessible_bank_index)?;
        checked_word_index(word_index)?;

        self.bank_words[accessible_bank_index][word_index] = value;
        self.synchronize_visible_window(register_bank, accessible_bank_index)
    }

    pub(crate) fn synchronize_visible_window(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        accessible_bank_index: usize,
    ) -> Result<(), DolrusError> {
        checked_bank_index(accessible_bank_index)?;

        for (word_index, lower_register_offset) in GBA_AUDIO_WAVE_RAM_LOWER_REGISTER_OFFSETS
            .iter()
            .copied()
            .enumerate()
        {
            let visible_word = self.bank_words[accessible_bank_index][word_index];
            register_bank.write_halfword(u32::from(lower_register_offset), visible_word as u16)?;
            register_bank.write_halfword(u32::from(lower_register_offset + 2), (visible_word >> 16) as u16)?;
        }

        Ok(())
    }

    pub(crate) fn read_sample(
        &self,
        bank_index: usize,
        sample_index: u8,
    ) -> Result<u8, DolrusError> {
        checked_bank_index(bank_index)?;
        if sample_index >= 32 {
            return Err(DolrusError::new(format!("GBA audio wave RAM sample index {sample_index} is out of range")));
        }

        let byte_index = usize::from(sample_index / 2);
        let word_index = byte_index / 4;
        let byte_in_word_index = byte_index % 4;
        let byte_shift = byte_in_word_index * 8;
        let byte_value = ((self.bank_words[bank_index][word_index] >> byte_shift) & 0xFF) as u8;

        if sample_index & 0x1 == 0 {
            Ok(byte_value >> 4)
        } else {
            Ok(byte_value & 0x0F)
        }
    }
}

fn checked_bank_index(bank_index: usize) -> Result<(), DolrusError> {
    if bank_index >= GBA_AUDIO_WAVE_RAM_BANK_COUNT {
        return Err(DolrusError::new(format!("GBA audio wave RAM bank index {bank_index} is out of range")));
    }

    Ok(())
}

fn checked_word_index(word_index: usize) -> Result<(), DolrusError> {
    if word_index >= GBA_AUDIO_WAVE_RAM_WORD_COUNT_PER_BANK {
        return Err(DolrusError::new(format!("GBA audio wave RAM word index {word_index} is out of range")));
    }

    Ok(())
}
