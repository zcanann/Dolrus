use crate::EffectGraphMemoryEffectPattern;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphDenseMemoryExecutorKind {
    #[default]
    Noop,
    Fill,
    TableInit,
    Copy,
    BlockMemory,
}

impl EffectGraphDenseMemoryExecutorKind {
    pub(crate) const fn from_memory_effect_pattern(memory_effect_pattern: EffectGraphMemoryEffectPattern) -> Option<Self> {
        match memory_effect_pattern {
            EffectGraphMemoryEffectPattern::FillCandidate => Some(Self::Fill),
            EffectGraphMemoryEffectPattern::TableInitCandidate => Some(Self::TableInit),
            EffectGraphMemoryEffectPattern::CopyCandidate => Some(Self::Copy),
            EffectGraphMemoryEffectPattern::BlockMemoryCandidate => Some(Self::BlockMemory),
            EffectGraphMemoryEffectPattern::None | EffectGraphMemoryEffectPattern::GenericMemoryEffect => None,
        }
    }
}
