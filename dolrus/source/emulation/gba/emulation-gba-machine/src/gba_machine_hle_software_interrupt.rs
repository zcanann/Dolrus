#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineHleSoftwareInterrupt {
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
    RegisterRamReset {
        reset_flags: u8,
    },
}
