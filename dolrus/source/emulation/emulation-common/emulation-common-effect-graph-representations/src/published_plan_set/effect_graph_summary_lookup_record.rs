use crate::{EffectGraphSummaryHandle, EffectInstructionSet};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphSummaryLookupRecord {
    entry_address: u64,
    end_address_exclusive: u64,
    instruction_set: EffectInstructionSet,
    summary_handle: EffectGraphSummaryHandle,
}

impl EffectGraphSummaryLookupRecord {
    pub(crate) const fn new(
        entry_address: u64,
        end_address_exclusive: u64,
        instruction_set: EffectInstructionSet,
        summary_handle: EffectGraphSummaryHandle,
    ) -> Self {
        Self {
            entry_address,
            end_address_exclusive,
            instruction_set,
            summary_handle,
        }
    }

    pub const fn entry_address(self) -> u64 {
        self.entry_address
    }

    pub const fn end_address_exclusive(self) -> u64 {
        self.end_address_exclusive
    }

    pub const fn instruction_set(self) -> EffectInstructionSet {
        self.instruction_set
    }

    pub const fn summary_handle(self) -> EffectGraphSummaryHandle {
        self.summary_handle
    }
}
