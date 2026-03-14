use emulation_gba_io::{
    GBA_IO_REGISTER_FIFO_A_HI_OFFSET, GBA_IO_REGISTER_FIFO_A_LO_OFFSET, GBA_IO_REGISTER_FIFO_B_HI_OFFSET, GBA_IO_REGISTER_FIFO_B_LO_OFFSET,
};

pub const GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaAudioDirectSoundChannelId {
    ChannelA,
    ChannelB,
}

impl GbaAudioDirectSoundChannelId {
    pub const ALL: [Self; GBA_AUDIO_DIRECT_SOUND_CHANNEL_COUNT] = [Self::ChannelA, Self::ChannelB];

    pub const fn fifo_register_offsets(self) -> (u16, u16) {
        match self {
            Self::ChannelA => (GBA_IO_REGISTER_FIFO_A_LO_OFFSET, GBA_IO_REGISTER_FIFO_A_HI_OFFSET),
            Self::ChannelB => (GBA_IO_REGISTER_FIFO_B_LO_OFFSET, GBA_IO_REGISTER_FIFO_B_HI_OFFSET),
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::ChannelA => 0,
            Self::ChannelB => 1,
        }
    }
}
