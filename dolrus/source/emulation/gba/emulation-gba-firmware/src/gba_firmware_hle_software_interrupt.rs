#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaFirmwareHleSoftwareInterrupt {
    ArcTan,
    ArcTan2,
    BgAffineSet,
    BitUnPack,
    CustomHalt,
    CpuFastSet,
    CpuSet,
    Div,
    DivArm,
    Diff16BitUnFilter,
    Diff8BitUnFilterVram,
    Diff8BitUnFilterWram,
    GetBiosChecksum,
    Halt,
    HuffUnComp,
    IntrWait,
    Lz77UnCompVram,
    Lz77UnCompWram,
    MidiKey2Freq,
    MultiBoot,
    ObjAffineSet,
    RegisterRamReset,
    RlUnCompVram,
    RlUnCompWram,
    SoundChannelClear,
    SoundBias,
    SoundDriverGetJumpList,
    SoundDriverInit,
    SoundDriverMain,
    SoundDriverMode,
    SoundDriverVsync,
    SoundDriverVsyncOff,
    SoundDriverVsyncOn,
    SoftReset,
    Stop,
    MusicPlayerContinue,
    MusicPlayerFadeOut,
    MusicPlayerOpen,
    MusicPlayerStart,
    MusicPlayerStop,
    HardReset,
    Sqrt,
    VBlankIntrWait,
}

impl GbaFirmwareHleSoftwareInterrupt {
    pub const fn decode_arm_opcode(opcode: u32) -> Option<Self> {
        if opcode & 0x0F00_0000 != 0x0F00_0000 {
            return None;
        }

        let immediate = opcode & 0x00FF_FFFF;
        let gba_arm_immediate = (immediate >> 16) & 0xFF;
        let legacy_low_immediate = immediate & 0xFF;

        if gba_arm_immediate != 0 {
            return Self::decode_immediate(gba_arm_immediate);
        }

        Self::decode_immediate(legacy_low_immediate)
    }

    pub const fn decode_thumb_opcode(opcode: u16) -> Option<Self> {
        if opcode & 0xFF00 != 0xDF00 {
            return None;
        }

        Self::decode_immediate((opcode & 0x00FF) as u32)
    }

    const fn decode_immediate(immediate: u32) -> Option<Self> {
        match immediate {
            0x09 => Some(Self::ArcTan),
            0x0A => Some(Self::ArcTan2),
            0x0E => Some(Self::BgAffineSet),
            0x10 => Some(Self::BitUnPack),
            0x27 => Some(Self::CustomHalt),
            0x0B => Some(Self::CpuSet),
            0x0C => Some(Self::CpuFastSet),
            0x06 => Some(Self::Div),
            0x07 => Some(Self::DivArm),
            0x18 => Some(Self::Diff16BitUnFilter),
            0x17 => Some(Self::Diff8BitUnFilterVram),
            0x16 => Some(Self::Diff8BitUnFilterWram),
            0x0D => Some(Self::GetBiosChecksum),
            0x02 => Some(Self::Halt),
            0x13 => Some(Self::HuffUnComp),
            0x04 => Some(Self::IntrWait),
            0x11 => Some(Self::Lz77UnCompWram),
            0x12 => Some(Self::Lz77UnCompVram),
            0x1F => Some(Self::MidiKey2Freq),
            0x25 => Some(Self::MultiBoot),
            0x0F => Some(Self::ObjAffineSet),
            0x14 => Some(Self::RlUnCompWram),
            0x15 => Some(Self::RlUnCompVram),
            0x01 => Some(Self::RegisterRamReset),
            0x1E => Some(Self::SoundChannelClear),
            0x19 => Some(Self::SoundBias),
            0x2A => Some(Self::SoundDriverGetJumpList),
            0x1A => Some(Self::SoundDriverInit),
            0x1C => Some(Self::SoundDriverMain),
            0x1B => Some(Self::SoundDriverMode),
            0x1D => Some(Self::SoundDriverVsync),
            0x28 => Some(Self::SoundDriverVsyncOff),
            0x29 => Some(Self::SoundDriverVsyncOn),
            0x00 => Some(Self::SoftReset),
            0x03 => Some(Self::Stop),
            0x23 => Some(Self::MusicPlayerContinue),
            0x24 => Some(Self::MusicPlayerFadeOut),
            0x20 => Some(Self::MusicPlayerOpen),
            0x21 => Some(Self::MusicPlayerStart),
            0x22 => Some(Self::MusicPlayerStop),
            0x26 => Some(Self::HardReset),
            0x08 => Some(Self::Sqrt),
            0x05 => Some(Self::VBlankIntrWait),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GbaFirmwareHleSoftwareInterrupt;

    #[test]
    fn decodes_register_ram_reset_from_arm_and_thumb_software_interrupts() {
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0001),
            Some(GbaFirmwareHleSoftwareInterrupt::RegisterRamReset)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF01),
            Some(GbaFirmwareHleSoftwareInterrupt::RegisterRamReset)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0000),
            Some(GbaFirmwareHleSoftwareInterrupt::SoftReset)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF00),
            Some(GbaFirmwareHleSoftwareInterrupt::SoftReset)
        );
    }

    #[test]
    fn decodes_interrupt_wait_helpers_from_arm_and_thumb_software_interrupts() {
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0002),
            Some(GbaFirmwareHleSoftwareInterrupt::Halt)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF02),
            Some(GbaFirmwareHleSoftwareInterrupt::Halt)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0003),
            Some(GbaFirmwareHleSoftwareInterrupt::Stop)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF03),
            Some(GbaFirmwareHleSoftwareInterrupt::Stop)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0004),
            Some(GbaFirmwareHleSoftwareInterrupt::IntrWait)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF04),
            Some(GbaFirmwareHleSoftwareInterrupt::IntrWait)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0005),
            Some(GbaFirmwareHleSoftwareInterrupt::VBlankIntrWait)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF05),
            Some(GbaFirmwareHleSoftwareInterrupt::VBlankIntrWait)
        );
    }

    #[test]
    fn decodes_cpu_set_and_cpu_fast_set_from_arm_and_thumb_software_interrupts() {
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_000B),
            Some(GbaFirmwareHleSoftwareInterrupt::CpuSet)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF0B),
            Some(GbaFirmwareHleSoftwareInterrupt::CpuSet)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_000C),
            Some(GbaFirmwareHleSoftwareInterrupt::CpuFastSet)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF0C),
            Some(GbaFirmwareHleSoftwareInterrupt::CpuFastSet)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0027),
            Some(GbaFirmwareHleSoftwareInterrupt::CustomHalt)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF27),
            Some(GbaFirmwareHleSoftwareInterrupt::CustomHalt)
        );
    }

    #[test]
    fn decodes_arithmetic_and_checksum_helpers_from_arm_and_thumb_software_interrupts() {
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0006),
            Some(GbaFirmwareHleSoftwareInterrupt::Div)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF06_0000),
            Some(GbaFirmwareHleSoftwareInterrupt::Div)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0x1F06_0000),
            Some(GbaFirmwareHleSoftwareInterrupt::Div)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF06),
            Some(GbaFirmwareHleSoftwareInterrupt::Div)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0007),
            Some(GbaFirmwareHleSoftwareInterrupt::DivArm)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF07),
            Some(GbaFirmwareHleSoftwareInterrupt::DivArm)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0008),
            Some(GbaFirmwareHleSoftwareInterrupt::Sqrt)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF08),
            Some(GbaFirmwareHleSoftwareInterrupt::Sqrt)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0009),
            Some(GbaFirmwareHleSoftwareInterrupt::ArcTan)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF09),
            Some(GbaFirmwareHleSoftwareInterrupt::ArcTan)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_000A),
            Some(GbaFirmwareHleSoftwareInterrupt::ArcTan2)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF0A),
            Some(GbaFirmwareHleSoftwareInterrupt::ArcTan2)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_000D),
            Some(GbaFirmwareHleSoftwareInterrupt::GetBiosChecksum)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF0D),
            Some(GbaFirmwareHleSoftwareInterrupt::GetBiosChecksum)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_001F),
            Some(GbaFirmwareHleSoftwareInterrupt::MidiKey2Freq)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF1F),
            Some(GbaFirmwareHleSoftwareInterrupt::MidiKey2Freq)
        );
    }

    #[test]
    fn decodes_affine_and_bit_unpack_helpers_from_arm_and_thumb_software_interrupts() {
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_000E),
            Some(GbaFirmwareHleSoftwareInterrupt::BgAffineSet)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF0E),
            Some(GbaFirmwareHleSoftwareInterrupt::BgAffineSet)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_000F),
            Some(GbaFirmwareHleSoftwareInterrupt::ObjAffineSet)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF0F),
            Some(GbaFirmwareHleSoftwareInterrupt::ObjAffineSet)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0010),
            Some(GbaFirmwareHleSoftwareInterrupt::BitUnPack)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF10),
            Some(GbaFirmwareHleSoftwareInterrupt::BitUnPack)
        );
    }

    #[test]
    fn decodes_sound_bias_from_arm_and_thumb_software_interrupts() {
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0019),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundBias)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF19),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundBias)
        );
    }

    #[test]
    fn decodes_stubbed_sound_driver_helpers_from_arm_and_thumb_software_interrupts() {
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_001A),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverInit)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF1A),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverInit)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_001B),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverMode)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF1B),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverMode)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_001C),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverMain)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF1C),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverMain)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_001D),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverVsync)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF1D),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverVsync)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_001E),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundChannelClear)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF1E),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundChannelClear)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0020),
            Some(GbaFirmwareHleSoftwareInterrupt::MusicPlayerOpen)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF20),
            Some(GbaFirmwareHleSoftwareInterrupt::MusicPlayerOpen)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0021),
            Some(GbaFirmwareHleSoftwareInterrupt::MusicPlayerStart)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF21),
            Some(GbaFirmwareHleSoftwareInterrupt::MusicPlayerStart)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0022),
            Some(GbaFirmwareHleSoftwareInterrupt::MusicPlayerStop)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF22),
            Some(GbaFirmwareHleSoftwareInterrupt::MusicPlayerStop)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0023),
            Some(GbaFirmwareHleSoftwareInterrupt::MusicPlayerContinue)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF23),
            Some(GbaFirmwareHleSoftwareInterrupt::MusicPlayerContinue)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0024),
            Some(GbaFirmwareHleSoftwareInterrupt::MusicPlayerFadeOut)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF24),
            Some(GbaFirmwareHleSoftwareInterrupt::MusicPlayerFadeOut)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0025),
            Some(GbaFirmwareHleSoftwareInterrupt::MultiBoot)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF25),
            Some(GbaFirmwareHleSoftwareInterrupt::MultiBoot)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0026),
            Some(GbaFirmwareHleSoftwareInterrupt::HardReset)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF26),
            Some(GbaFirmwareHleSoftwareInterrupt::HardReset)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0028),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverVsyncOff)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF28),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverVsyncOff)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0029),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverVsyncOn)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF29),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverVsyncOn)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_002A),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverGetJumpList)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF2A),
            Some(GbaFirmwareHleSoftwareInterrupt::SoundDriverGetJumpList)
        );
    }

    #[test]
    fn decodes_ram_transform_and_decompression_helpers_from_arm_and_thumb_software_interrupts() {
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0013),
            Some(GbaFirmwareHleSoftwareInterrupt::HuffUnComp)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF13),
            Some(GbaFirmwareHleSoftwareInterrupt::HuffUnComp)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0011),
            Some(GbaFirmwareHleSoftwareInterrupt::Lz77UnCompWram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF11),
            Some(GbaFirmwareHleSoftwareInterrupt::Lz77UnCompWram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0012),
            Some(GbaFirmwareHleSoftwareInterrupt::Lz77UnCompVram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF12),
            Some(GbaFirmwareHleSoftwareInterrupt::Lz77UnCompVram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0014),
            Some(GbaFirmwareHleSoftwareInterrupt::RlUnCompWram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF14),
            Some(GbaFirmwareHleSoftwareInterrupt::RlUnCompWram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0015),
            Some(GbaFirmwareHleSoftwareInterrupt::RlUnCompVram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF15),
            Some(GbaFirmwareHleSoftwareInterrupt::RlUnCompVram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0016),
            Some(GbaFirmwareHleSoftwareInterrupt::Diff8BitUnFilterWram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF16),
            Some(GbaFirmwareHleSoftwareInterrupt::Diff8BitUnFilterWram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0017),
            Some(GbaFirmwareHleSoftwareInterrupt::Diff8BitUnFilterVram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF17),
            Some(GbaFirmwareHleSoftwareInterrupt::Diff8BitUnFilterVram)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_0018),
            Some(GbaFirmwareHleSoftwareInterrupt::Diff16BitUnFilter)
        );
        assert_eq!(
            GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDF18),
            Some(GbaFirmwareHleSoftwareInterrupt::Diff16BitUnFilter)
        );
    }

    #[test]
    fn ignores_non_matching_and_unsupported_software_interrupt_opcodes() {
        assert_eq!(GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xE3A0_0001), None);
        assert_eq!(GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(0xEF00_00FF), None);
        assert_eq!(GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0x2001), None);
        assert_eq!(GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(0xDFFF), None);
    }
}
