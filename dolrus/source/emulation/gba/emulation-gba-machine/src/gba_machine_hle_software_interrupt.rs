#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineHleSoftwareInterrupt {
    RegisterRamReset { reset_flags: u8 },
}
