use super::RuntimeGbaEffectGraphStartupAnalysis;
use super::runtime_gba_effect_graph_bulk_memory_plan_import_batches::RuntimeGbaEffectGraphBulkMemoryPlanImportBatches;
use super::runtime_gba_effect_graph_prepared_import_batches::{RuntimeGbaEffectGraphPreparedEntryImportBatch, RuntimeGbaEffectGraphPreparedEntryImportBatches};
use emulation_gba_machine::{
    GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiBulkMemoryPlanImportSummary, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
    GbaMachineArm7tdmiPreparedControlEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport,
};
use std::sync::Arc;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct RuntimeGbaEffectGraphPreparedPublicationImports {
    bulk_memory_plan_imports: RuntimeGbaEffectGraphBulkMemoryPlanImportBatches,
    prepared_entry_imports: Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]>,
}

#[derive(Debug)]
pub(crate) struct RuntimeGbaEffectGraphStartupPreparedPublicationImports<'a> {
    bulk_memory_plan_imports: &'a RuntimeGbaEffectGraphBulkMemoryPlanImportBatches,
    prepared_entry_imports: &'a RuntimeGbaEffectGraphPreparedEntryImportBatches,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RuntimeGbaEffectGraphPreparedPublicationImportView<'a> {
    bulk_memory_plan_imports: &'a RuntimeGbaEffectGraphBulkMemoryPlanImportBatches,
    prepared_entry_import_batches: &'a [RuntimeGbaEffectGraphPreparedEntryImportBatch],
}

impl RuntimeGbaEffectGraphPreparedPublicationImports {
    pub(crate) fn from_startup_analysis(analysis: &RuntimeGbaEffectGraphStartupAnalysis) -> Self {
        Self {
            bulk_memory_plan_imports: analysis.bulk_memory_plan_imports().clone(),
            prepared_entry_imports: analysis.static_prepared_entry_imports().clone_shared_batches(),
        }
    }

    pub(crate) fn from_startup_analysis_with_prepared_entry_imports(
        analysis: &RuntimeGbaEffectGraphStartupAnalysis,
        prepared_entry_imports: Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]>,
    ) -> Self {
        Self {
            bulk_memory_plan_imports: analysis.bulk_memory_plan_imports().clone(),
            prepared_entry_imports,
        }
    }

    pub(crate) fn from_refined_analysis_overlaying_base_publication_with_seeded_baseline_packages(
        refined_analysis: &RuntimeGbaEffectGraphStartupAnalysis,
        baseline_analysis: &RuntimeGbaEffectGraphStartupAnalysis,
        base_publication_imports: Self,
        arm_seed_addresses: &[u64],
        thumb_seed_addresses: &[u64],
    ) -> Self {
        let baseline_seed_batches = baseline_analysis
            .static_prepared_entry_imports()
            .clone_shared_batches_containing_seed_addresses(arm_seed_addresses, thumb_seed_addresses);
        let base_and_seed_prepared_entry_imports =
            appended_prepared_entry_import_batches(base_publication_imports.prepared_entry_imports, &baseline_seed_batches);
        Self {
            bulk_memory_plan_imports: base_publication_imports
                .bulk_memory_plan_imports
                .appended_with(refined_analysis.bulk_memory_plan_imports()),
            prepared_entry_imports: appended_prepared_entry_import_batches(
                base_and_seed_prepared_entry_imports,
                refined_analysis.static_prepared_entry_imports().batches(),
            ),
        }
    }

    pub(crate) fn as_view(&self) -> RuntimeGbaEffectGraphPreparedPublicationImportView<'_> {
        RuntimeGbaEffectGraphPreparedPublicationImportView::new(&self.bulk_memory_plan_imports, &self.prepared_entry_imports)
    }
}

impl<'a> RuntimeGbaEffectGraphStartupPreparedPublicationImports<'a> {
    pub(crate) fn from_startup_analysis(analysis: &'a RuntimeGbaEffectGraphStartupAnalysis) -> Self {
        Self {
            bulk_memory_plan_imports: analysis.bulk_memory_plan_imports(),
            prepared_entry_imports: analysis.static_prepared_entry_imports(),
        }
    }

    pub(crate) fn as_view(&self) -> RuntimeGbaEffectGraphPreparedPublicationImportView<'_> {
        RuntimeGbaEffectGraphPreparedPublicationImportView::new(self.bulk_memory_plan_imports, self.prepared_entry_imports.batches())
    }
}

impl<'a> RuntimeGbaEffectGraphPreparedPublicationImportView<'a> {
    pub(crate) const fn new(
        bulk_memory_plan_imports: &'a RuntimeGbaEffectGraphBulkMemoryPlanImportBatches,
        prepared_entry_import_batches: &'a [RuntimeGbaEffectGraphPreparedEntryImportBatch],
    ) -> Self {
        Self {
            bulk_memory_plan_imports,
            prepared_entry_import_batches,
        }
    }

    pub(crate) fn bulk_memory_plan_import_batch_slices(self) -> &'a [Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>] {
        self.bulk_memory_plan_imports.batches()
    }

    pub(crate) fn bulk_memory_plan_import_summary(self) -> &'a GbaMachineArm7tdmiBulkMemoryPlanImportSummary {
        self.bulk_memory_plan_imports.summary()
    }

    pub(crate) fn prepared_payload_entry_import_batches(
        self
    ) -> impl Iterator<
        Item = (
            &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
            &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
            &'a [GbaMachineArm7tdmiPreparedControlEntryImport],
        ),
    > {
        self.prepared_entry_import_batches.iter().map(|batch| {
            (
                batch.static_prepared_register_entry_imports(),
                batch.static_prepared_block_memory_entry_imports(),
                batch.static_prepared_control_entry_imports(),
            )
        })
    }
}

fn appended_prepared_entry_import_batches(
    leading_batches: Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]>,
    trailing_batches: &[RuntimeGbaEffectGraphPreparedEntryImportBatch],
) -> Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]> {
    if leading_batches.is_empty() {
        return trailing_batches.to_vec().into();
    }
    if trailing_batches.is_empty() {
        return leading_batches;
    }

    let mut batches = Vec::with_capacity(leading_batches.len().saturating_add(trailing_batches.len()));
    batches.extend(leading_batches.iter().cloned());
    batches.extend(trailing_batches.iter().cloned());
    batches.into()
}

#[cfg(test)]
mod tests {
    use super::{RuntimeGbaEffectGraphBulkMemoryPlanImportBatches, RuntimeGbaEffectGraphPreparedPublicationImportView, appended_prepared_entry_import_batches};
    use crate::{RuntimeGbaEffectGraphPreparedEntryImportBatch, RuntimeGbaEffectGraphPreparedEntryImportBatches};
    use emulation_arm_core::ArmExecutionMode;
    use emulation_gba_machine::{
        GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedControlEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport,
    };
    use std::sync::Arc;

    #[test]
    fn prepared_payload_entry_import_batches_preserve_prepared_entry_shards() {
        let first_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1);
        let second_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Arm, 2);
        let first_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_2000, ArmExecutionMode::Thumb, 3);
        let second_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_3000, ArmExecutionMode::Arm, 4);
        let control_import = GbaMachineArm7tdmiPreparedControlEntryImport::default();
        let prepared_entry_imports = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_test_batches(vec![
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(vec![first_register_import], Vec::new()),
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(vec![second_register_import], vec![first_memory_import]),
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors_with_control(Vec::new(), vec![second_memory_import], vec![control_import]),
        ]);
        let bulk_memory_plan_imports = RuntimeGbaEffectGraphBulkMemoryPlanImportBatches::default();
        let publication_imports = RuntimeGbaEffectGraphPreparedPublicationImportView::new(&bulk_memory_plan_imports, prepared_entry_imports.batches());
        let prepared_payload_batches = publication_imports
            .prepared_payload_entry_import_batches()
            .collect::<Vec<_>>();

        assert_eq!(prepared_payload_batches.len(), 3);
        assert_eq!(prepared_payload_batches[0].0, &[first_register_import]);
        assert!(prepared_payload_batches[0].1.is_empty());
        assert!(prepared_payload_batches[0].2.is_empty());
        assert_eq!(prepared_payload_batches[1].0, &[second_register_import]);
        assert_eq!(prepared_payload_batches[1].1, &[first_memory_import]);
        assert!(prepared_payload_batches[1].2.is_empty());
        assert!(prepared_payload_batches[2].0.is_empty());
        assert_eq!(prepared_payload_batches[2].1, &[second_memory_import]);
        assert_eq!(prepared_payload_batches[2].2, &[control_import]);
    }

    #[test]
    fn owned_publication_imports_share_prepared_entry_shard_batches() {
        let register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1);
        let prepared_entry_imports = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_test_batches(vec![
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(vec![register_import], Vec::new()),
        ]);

        let shared_batches = prepared_entry_imports.clone_shared_batches();
        let publication_entry_imports = prepared_entry_imports.clone_shared_batches();

        assert!(Arc::ptr_eq(&shared_batches, &publication_entry_imports));
        assert_eq!(publication_entry_imports[0].static_prepared_register_entry_imports(), &[register_import]);
    }

    #[test]
    fn appended_prepared_entry_import_batches_keep_base_before_refined_batches() {
        let base_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1);
        let refined_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 1);
        let base_batches: Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]> =
            vec![RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(vec![base_register_import], Vec::new())].into();
        let refined_batches = [RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(vec![refined_register_import], Vec::new())];

        let publication_entry_imports = appended_prepared_entry_import_batches(Arc::clone(&base_batches), &refined_batches);

        assert_eq!(publication_entry_imports.len(), 2);
        assert_eq!(publication_entry_imports[0].static_prepared_register_entry_imports(), &[base_register_import]);
        assert_eq!(
            publication_entry_imports[1].static_prepared_register_entry_imports(),
            &[refined_register_import]
        );
    }

    #[test]
    fn appended_prepared_entry_import_batches_reuses_base_when_refinement_is_empty() {
        let base_batches: Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]> =
            vec![RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(Vec::new(), Vec::new())].into();

        let publication_entry_imports = appended_prepared_entry_import_batches(Arc::clone(&base_batches), &[]);

        assert!(Arc::ptr_eq(&base_batches, &publication_entry_imports));
    }
}
