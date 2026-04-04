#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineHleSoftwareInterrupt {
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
    HuffUnComp {
        destination_address: u32,
        source_address: u32,
    },
    Lz77UnCompVram {
        destination_address: u32,
        source_address: u32,
    },
    Lz77UnCompWram {
        destination_address: u32,
        source_address: u32,
    },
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
}
