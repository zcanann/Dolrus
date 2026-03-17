const GBA_AUDIO_DIRECT_SOUND_FIFO_WORD_CAPACITY: usize = 8;
const GBA_AUDIO_DIRECT_SOUND_SAMPLES_PER_FIFO_WORD: u8 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaAudioDirectSoundSampleOutcome {
    dma_refill_requested: bool,
    output_sample: i8,
}

impl GbaAudioDirectSoundSampleOutcome {
    pub const fn dma_refill_requested(self) -> bool {
        self.dma_refill_requested
    }

    pub const fn output_sample(self) -> i8 {
        self.output_sample
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaAudioDirectSoundChannel {
    current_output_sample: i8,
    fifo_words: [u32; GBA_AUDIO_DIRECT_SOUND_FIFO_WORD_CAPACITY],
    fifo_read_index: usize,
    fifo_write_index: usize,
    internal_remaining_sample_byte_count: u8,
    internal_sample_word: u32,
}

impl Default for GbaAudioDirectSoundChannel {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaAudioDirectSoundChannel {
    pub(crate) fn new() -> Self {
        Self {
            current_output_sample: 0,
            fifo_words: [0; GBA_AUDIO_DIRECT_SOUND_FIFO_WORD_CAPACITY],
            fifo_read_index: 0,
            fifo_write_index: 0,
            internal_remaining_sample_byte_count: 0,
            internal_sample_word: 0,
        }
    }

    pub(crate) fn consume_sample_byte(&mut self) -> GbaAudioDirectSoundSampleOutcome {
        let queued_word_count = self.queued_word_count();
        let dma_refill_requested = GBA_AUDIO_DIRECT_SOUND_FIFO_WORD_CAPACITY - queued_word_count > 4;

        if self.internal_remaining_sample_byte_count == 0 && queued_word_count != 0 {
            self.internal_sample_word = self.fifo_words[self.fifo_read_index];
            self.internal_remaining_sample_byte_count = GBA_AUDIO_DIRECT_SOUND_SAMPLES_PER_FIFO_WORD;
            self.fifo_read_index = next_fifo_index(self.fifo_read_index);
        }

        let output_sample = self.internal_sample_word as u8 as i8;
        if self.internal_remaining_sample_byte_count != 0 {
            self.internal_sample_word >>= 8;
            self.internal_remaining_sample_byte_count -= 1;
        }
        self.current_output_sample = output_sample;

        GbaAudioDirectSoundSampleOutcome {
            dma_refill_requested,
            output_sample,
        }
    }

    fn queued_word_count(&self) -> usize {
        if self.fifo_write_index >= self.fifo_read_index {
            self.fifo_write_index - self.fifo_read_index
        } else {
            GBA_AUDIO_DIRECT_SOUND_FIFO_WORD_CAPACITY - self.fifo_read_index + self.fifo_write_index
        }
    }

    pub(crate) fn reset_queue(&mut self) {
        self.current_output_sample = 0;
        self.fifo_read_index = 0;
        self.fifo_write_index = 0;
        self.internal_remaining_sample_byte_count = 0;
        self.internal_sample_word = 0;
    }

    pub(crate) fn write_word(
        &mut self,
        sample_word: u32,
    ) -> u32 {
        self.fifo_words[self.fifo_write_index] = sample_word;
        self.fifo_write_index = next_fifo_index(self.fifo_write_index);
        self.fifo_words[self.fifo_write_index]
    }

    pub(crate) const fn current_output_sample(&self) -> i8 {
        self.current_output_sample
    }
}

fn next_fifo_index(current_index: usize) -> usize {
    let next_index = current_index + 1;
    if next_index == GBA_AUDIO_DIRECT_SOUND_FIFO_WORD_CAPACITY {
        return 0;
    }

    next_index
}
