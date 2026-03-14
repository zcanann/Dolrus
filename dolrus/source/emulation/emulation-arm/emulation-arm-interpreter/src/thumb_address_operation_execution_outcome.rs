#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbAddressOperationExecutionOutcome {
    RegisterWrite { register_index: usize, value: u32 },
}
