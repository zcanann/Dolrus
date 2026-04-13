#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WiiMachineApploaderMainLoopDisposition {
    Continue,
    AdvanceToClose,
}
