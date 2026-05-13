use crate::{EffectGraphDenseMemoryExecutorContract, EffectGraphExecutableEffectBlockHandle, EffectGraphSummaryBundle};
use common_types::{ArenaHandle, PagedArena};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphDenseMemoryExecutorContracts {
    contracts: PagedArena<EffectGraphDenseMemoryExecutorContract>,
    contract_handles_by_effect_block_index: Vec<ArenaHandle>,
}

impl EffectGraphDenseMemoryExecutorContracts {
    pub fn from_bundle(bundle: &EffectGraphSummaryBundle) -> Self {
        let mut contracts = PagedArena::new();
        contracts.ensure_min_capacity(bundle.executable_effect_blocks().len().saturating_add(1));
        let mut contract_handles_by_effect_block_index = Vec::with_capacity(bundle.executable_effect_blocks().len());

        for (effect_block_index, effect_block) in bundle.executable_effect_blocks().iter().copied().enumerate() {
            let contract_handle = u32::try_from(effect_block_index)
                .ok()
                .map(EffectGraphExecutableEffectBlockHandle::new)
                .and_then(|effect_block_handle| EffectGraphDenseMemoryExecutorContract::from_effect_block(effect_block_handle, effect_block))
                .map(|contract| contracts.insert(contract))
                .unwrap_or_default();
            contract_handles_by_effect_block_index.push(contract_handle);
        }

        Self {
            contracts,
            contract_handles_by_effect_block_index,
        }
    }

    pub fn contract(
        &self,
        handle: ArenaHandle,
    ) -> &EffectGraphDenseMemoryExecutorContract {
        self.contracts.get(handle)
    }

    pub fn contract_handle_for_effect_block(
        &self,
        effect_block_handle: EffectGraphExecutableEffectBlockHandle,
    ) -> ArenaHandle {
        self.contract_handles_by_effect_block_index
            .get(effect_block_handle.as_usize())
            .copied()
            .unwrap_or_default()
    }

    pub fn contract_count(&self) -> usize {
        self.contract_handles_by_effect_block_index
            .iter()
            .filter(|handle| !handle.is_dummy())
            .count()
    }
}
