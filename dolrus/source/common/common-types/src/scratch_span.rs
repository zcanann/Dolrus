#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ScratchSpan {
    pub start: usize,
    pub len: usize,
}

impl ScratchSpan {
    pub const fn empty() -> Self {
        Self { start: 0, len: 0 }
    }
}
