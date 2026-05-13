#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EffectGraphSummaryHandle(u32);

impl EffectGraphSummaryHandle {
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    pub const fn as_usize(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EffectGraphExecutableEffectBlockHandle(u32);

impl EffectGraphExecutableEffectBlockHandle {
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    pub const fn as_usize(self) -> usize {
        self.0 as usize
    }

    pub(crate) const fn plus_one(self) -> u32 {
        self.0.saturating_add(1)
    }
}
