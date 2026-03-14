#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThumbDataProcessingExecutionOutcome {
    RegisterWrite { register_index: usize, value: u32 },
    StatusOnly,
}
