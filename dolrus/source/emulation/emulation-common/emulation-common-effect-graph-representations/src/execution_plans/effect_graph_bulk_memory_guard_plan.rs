use crate::{EffectGraphDenseMemoryExecutorContract, EffectGraphMemoryEffectLayout};

use super::effect_graph_optional_register::optional_register_mask;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphBulkMemoryGuardPlan {
    required_register_invariant_mask: u16,
    address_register_mask: u16,
    data_register_mask: u16,
}

impl EffectGraphBulkMemoryGuardPlan {
    pub(crate) const fn from_contract(contract: EffectGraphDenseMemoryExecutorContract) -> Self {
        Self {
            required_register_invariant_mask: contract.required_register_invariant_mask(),
            address_register_mask: optional_register_mask(contract.source_base_register_index())
                | optional_register_mask(contract.destination_base_register_index()),
            data_register_mask: contract.data_register_mask(),
        }
    }

    pub(crate) const fn from_memory_effect_layout(
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        required_register_invariant_mask: u16,
    ) -> Self {
        Self {
            required_register_invariant_mask,
            address_register_mask: optional_register_mask(memory_effect_layout.source_base_register_index())
                | optional_register_mask(memory_effect_layout.destination_base_register_index()),
            data_register_mask: memory_effect_layout.data_register_mask(),
        }
    }

    pub const fn required_register_invariant_mask(self) -> u16 {
        self.required_register_invariant_mask
    }

    pub const fn address_register_mask(self) -> u16 {
        self.address_register_mask
    }

    pub const fn data_register_mask(self) -> u16 {
        self.data_register_mask
    }

    pub const fn dynamic_register_mask(self) -> u16 {
        self.address_register_mask | self.data_register_mask
    }
}
