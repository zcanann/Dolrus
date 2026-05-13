use crate::{EffectGraphBulkMemoryPlan, EffectGraphDenseMemoryExecutorContracts, EffectGraphExecutableEffectBlockHandle, EffectGraphSummaryBundle};
use common_types::{ArenaHandle, PagedArena};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphBulkMemoryPlans {
    plans: PagedArena<EffectGraphBulkMemoryPlan>,
    plan_handles_by_effect_block_index: Vec<ArenaHandle>,
}

impl EffectGraphBulkMemoryPlans {
    pub fn from_bundle_and_contracts(
        bundle: &EffectGraphSummaryBundle,
        contracts: &EffectGraphDenseMemoryExecutorContracts,
    ) -> Self {
        let mut plans = PagedArena::new();
        plans.ensure_min_capacity(bundle.executable_effect_blocks().len().saturating_add(1));
        let mut plan_handles_by_effect_block_index = Vec::with_capacity(bundle.executable_effect_blocks().len());

        for (effect_block_index, _effect_block) in bundle.executable_effect_blocks().iter().enumerate() {
            let plan_handle = u32::try_from(effect_block_index)
                .ok()
                .map(EffectGraphExecutableEffectBlockHandle::new)
                .map(|effect_block_handle| contracts.contract_handle_for_effect_block(effect_block_handle))
                .and_then(|contract_handle| {
                    EffectGraphBulkMemoryPlan::from_contract(contract_handle, *contracts.contract(contract_handle)).map(|plan| plans.insert(plan))
                })
                .unwrap_or_default();
            plan_handles_by_effect_block_index.push(plan_handle);
        }

        Self {
            plans,
            plan_handles_by_effect_block_index,
        }
    }

    pub fn plan(
        &self,
        handle: ArenaHandle,
    ) -> &EffectGraphBulkMemoryPlan {
        self.plans.get(handle)
    }

    pub fn plan_handle_for_effect_block(
        &self,
        effect_block_handle: EffectGraphExecutableEffectBlockHandle,
    ) -> ArenaHandle {
        self.plan_handles_by_effect_block_index
            .get(effect_block_handle.as_usize())
            .copied()
            .unwrap_or_default()
    }

    pub fn plan_count(&self) -> usize {
        self.plan_handles_by_effect_block_index
            .iter()
            .filter(|handle| !handle.is_dummy())
            .count()
    }
}
