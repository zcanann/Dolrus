use emulation_gba_timers::GbaTimerId;

use crate::GbaAudioDirectSoundChannelId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaAudioDirectSoundControl {
    raw_value: u16,
}

impl GbaAudioDirectSoundControl {
    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn direct_sound_channel_full_volume(
        self,
        channel_id: GbaAudioDirectSoundChannelId,
    ) -> bool {
        let volume_bit_index = match channel_id {
            GbaAudioDirectSoundChannelId::ChannelA => 2,
            GbaAudioDirectSoundChannelId::ChannelB => 3,
        };

        ((self.raw_value >> volume_bit_index) & 0x01) != 0
    }

    pub const fn direct_sound_left_enabled(
        self,
        channel_id: GbaAudioDirectSoundChannelId,
    ) -> bool {
        let left_enable_bit_index = match channel_id {
            GbaAudioDirectSoundChannelId::ChannelA => 9,
            GbaAudioDirectSoundChannelId::ChannelB => 13,
        };

        ((self.raw_value >> left_enable_bit_index) & 0x01) != 0
    }

    pub const fn direct_sound_right_enabled(
        self,
        channel_id: GbaAudioDirectSoundChannelId,
    ) -> bool {
        let right_enable_bit_index = match channel_id {
            GbaAudioDirectSoundChannelId::ChannelA => 8,
            GbaAudioDirectSoundChannelId::ChannelB => 12,
        };

        ((self.raw_value >> right_enable_bit_index) & 0x01) != 0
    }

    pub const fn psg_master_volume(self) -> u8 {
        (self.raw_value & 0x0003) as u8
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn reset_requested(
        self,
        channel_id: GbaAudioDirectSoundChannelId,
    ) -> bool {
        let reset_bit_index = match channel_id {
            GbaAudioDirectSoundChannelId::ChannelA => 11,
            GbaAudioDirectSoundChannelId::ChannelB => 15,
        };

        ((self.raw_value >> reset_bit_index) & 0x01) != 0
    }

    pub const fn timer_id(
        self,
        channel_id: GbaAudioDirectSoundChannelId,
    ) -> GbaTimerId {
        let timer_select_bit_index = match channel_id {
            GbaAudioDirectSoundChannelId::ChannelA => 10,
            GbaAudioDirectSoundChannelId::ChannelB => 14,
        };

        if ((self.raw_value >> timer_select_bit_index) & 0x01) != 0 {
            GbaTimerId::Timer1
        } else {
            GbaTimerId::Timer0
        }
    }
}

impl From<u16> for GbaAudioDirectSoundControl {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}
