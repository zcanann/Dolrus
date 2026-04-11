#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineHleSoftwareInterrupt {
    ArcTan {
        input: u32,
    },
    ArcTan2 {
        x: u32,
        y: u32,
    },
    BgAffineSet {
        destination_address: u32,
        source_address: u32,
        transform_count: u32,
    },
    BitUnPack {
        destination_address: u32,
        info_address: u32,
        source_address: u32,
    },
    CustomHalt {
        halt_control: u8,
    },
    CpuFastSet {
        control: u32,
        destination_address: u32,
        source_address: u32,
    },
    CpuSet {
        control: u32,
        destination_address: u32,
        source_address: u32,
    },
    Div {
        denominator: u32,
        numerator: u32,
    },
    DivArm {
        denominator: u32,
        numerator: u32,
    },
    Diff16BitUnFilter {
        destination_address: u32,
        source_address: u32,
    },
    Diff8BitUnFilterVram {
        destination_address: u32,
        source_address: u32,
    },
    Diff8BitUnFilterWram {
        destination_address: u32,
        source_address: u32,
    },
    GetBiosChecksum,
    Halt,
    HuffUnComp {
        destination_address: u32,
        source_address: u32,
    },
    IntrWait {
        discard_existing: bool,
        interrupt_mask: u16,
    },
    Lz77UnCompVram {
        destination_address: u32,
        source_address: u32,
    },
    Lz77UnCompWram {
        destination_address: u32,
        source_address: u32,
    },
    MidiKey2Freq {
        fractional_key: u32,
        key_argument_address: u32,
        pitch: u32,
    },
    MultiBoot,
    ObjAffineSet {
        destination_address: u32,
        destination_stride: u32,
        source_address: u32,
        transform_count: u32,
    },
    RegisterRamReset {
        reset_flags: u8,
    },
    RlUnCompVram {
        destination_address: u32,
        source_address: u32,
    },
    RlUnCompWram {
        destination_address: u32,
        source_address: u32,
    },
    SoundChannelClear,
    SoundBias {
        bias_level: u32,
    },
    SoundDriverGetJumpList {
        destination_address: u32,
    },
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
    Sqrt {
        input: u32,
    },
    VBlankIntrWait,
}
