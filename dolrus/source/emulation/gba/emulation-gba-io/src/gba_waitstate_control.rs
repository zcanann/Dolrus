#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaGamePakWaitstateSlot {
    WaitState0,
    WaitState1,
    WaitState2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaWaitstateControl {
    raw_value: u16,
}

impl GbaWaitstateControl {
    const GBA_ROM_WAITSTATES: [u8; 4] = [4, 3, 2, 8];
    const GBA_ROM_WAITSTATES_SEQ: [u8; 6] = [2, 1, 4, 1, 8, 1];

    pub const fn new(raw_value: u16) -> Self {
        Self { raw_value }
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn game_pak_prefetch_enabled(self) -> bool {
        self.raw_value & 0x4000 != 0
    }

    pub const fn rom_halfword_cycles(
        self,
        slot: GbaGamePakWaitstateSlot,
        sequential: bool,
    ) -> u8 {
        if sequential {
            return Self::GBA_ROM_WAITSTATES_SEQ[self.rom_sequential_index(slot) as usize];
        }

        Self::GBA_ROM_WAITSTATES[self.rom_nonsequential_index(slot) as usize]
    }

    pub const fn rom_word_cycles(
        self,
        slot: GbaGamePakWaitstateSlot,
        sequential: bool,
    ) -> u8 {
        if sequential {
            let sequential_halfword_cycles = self.rom_halfword_cycles(slot, true);
            return sequential_halfword_cycles.saturating_mul(2).saturating_add(1);
        }

        self.rom_halfword_cycles(slot, false)
            .saturating_add(1)
            .saturating_add(self.rom_halfword_cycles(slot, true))
    }

    pub const fn sram_halfword_cycles(self) -> u8 {
        Self::GBA_ROM_WAITSTATES[(self.raw_value & 0x0003) as usize]
    }

    pub const fn sram_word_cycles(self) -> u8 {
        self.sram_halfword_cycles().saturating_mul(2).saturating_add(1)
    }

    const fn rom_nonsequential_index(
        self,
        slot: GbaGamePakWaitstateSlot,
    ) -> u16 {
        match slot {
            GbaGamePakWaitstateSlot::WaitState0 => (self.raw_value >> 2) & 0x0003,
            GbaGamePakWaitstateSlot::WaitState1 => (self.raw_value >> 5) & 0x0003,
            GbaGamePakWaitstateSlot::WaitState2 => (self.raw_value >> 8) & 0x0003,
        }
    }

    const fn rom_sequential_index(
        self,
        slot: GbaGamePakWaitstateSlot,
    ) -> u16 {
        match slot {
            GbaGamePakWaitstateSlot::WaitState0 => (self.raw_value >> 4) & 0x0001,
            GbaGamePakWaitstateSlot::WaitState1 => ((self.raw_value >> 7) & 0x0001) + 2,
            GbaGamePakWaitstateSlot::WaitState2 => ((self.raw_value >> 10) & 0x0001) + 4,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GbaGamePakWaitstateSlot, GbaWaitstateControl};

    #[test]
    fn decodes_default_waitcnt_rom_and_sram_cycles() {
        let waitstate_control = GbaWaitstateControl::new(0x0000);

        assert_eq!(waitstate_control.raw_value(), 0x0000);
        assert_eq!(waitstate_control.sram_halfword_cycles(), 4);
        assert_eq!(waitstate_control.sram_word_cycles(), 9);
        assert_eq!(waitstate_control.rom_halfword_cycles(GbaGamePakWaitstateSlot::WaitState0, false), 4);
        assert_eq!(waitstate_control.rom_halfword_cycles(GbaGamePakWaitstateSlot::WaitState0, true), 2);
        assert_eq!(waitstate_control.rom_word_cycles(GbaGamePakWaitstateSlot::WaitState0, false), 7);
        assert_eq!(waitstate_control.rom_word_cycles(GbaGamePakWaitstateSlot::WaitState0, true), 5);
        assert!(!waitstate_control.game_pak_prefetch_enabled());
    }

    #[test]
    fn decodes_waitcnt_rom_slots_independently() {
        let waitstate_control = GbaWaitstateControl::new(0x479F);

        assert_eq!(waitstate_control.raw_value(), 0x479F);
        assert_eq!(waitstate_control.sram_halfword_cycles(), 8);
        assert_eq!(waitstate_control.rom_halfword_cycles(GbaGamePakWaitstateSlot::WaitState0, false), 8);
        assert_eq!(waitstate_control.rom_halfword_cycles(GbaGamePakWaitstateSlot::WaitState0, true), 1);
        assert_eq!(waitstate_control.rom_word_cycles(GbaGamePakWaitstateSlot::WaitState0, false), 10);
        assert_eq!(waitstate_control.rom_halfword_cycles(GbaGamePakWaitstateSlot::WaitState1, false), 4);
        assert_eq!(waitstate_control.rom_halfword_cycles(GbaGamePakWaitstateSlot::WaitState1, true), 1);
        assert_eq!(waitstate_control.rom_halfword_cycles(GbaGamePakWaitstateSlot::WaitState2, false), 8);
        assert_eq!(waitstate_control.rom_halfword_cycles(GbaGamePakWaitstateSlot::WaitState2, true), 1);
        assert!(waitstate_control.game_pak_prefetch_enabled());
    }
}
