use crate::{EffectGraphBulkMemoryPlans, EffectGraphDenseMemoryExecutorContracts, EffectGraphSummaryBundle};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedSummaryBundle {
    summary_bundle: EffectGraphSummaryBundle,
    dense_memory_executor_contracts: EffectGraphDenseMemoryExecutorContracts,
    bulk_memory_plans: EffectGraphBulkMemoryPlans,
}

impl EffectGraphPreparedSummaryBundle {
    pub fn new(summary_bundle: EffectGraphSummaryBundle) -> Self {
        let dense_memory_executor_contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&summary_bundle);
        let bulk_memory_plans = EffectGraphBulkMemoryPlans::from_bundle_and_contracts(&summary_bundle, &dense_memory_executor_contracts);
        Self {
            summary_bundle,
            dense_memory_executor_contracts,
            bulk_memory_plans,
        }
    }

    pub const fn summary_bundle(&self) -> &EffectGraphSummaryBundle {
        &self.summary_bundle
    }

    pub const fn dense_memory_executor_contracts(&self) -> &EffectGraphDenseMemoryExecutorContracts {
        &self.dense_memory_executor_contracts
    }

    pub const fn bulk_memory_plans(&self) -> &EffectGraphBulkMemoryPlans {
        &self.bulk_memory_plans
    }
}

#[cfg(test)]
mod tests {
    use super::EffectGraphPreparedSummaryBundle;
    use common_types::ArenaHandle;

    #[test]
    fn default_prepared_bundle_uses_noop_zero_handles() {
        let prepared_bundle = EffectGraphPreparedSummaryBundle::default();

        assert!(
            prepared_bundle
                .dense_memory_executor_contracts()
                .contract(ArenaHandle::default())
                .is_noop()
        );
        assert!(
            prepared_bundle
                .bulk_memory_plans()
                .plan(ArenaHandle::default())
                .is_noop()
        );
    }
}
