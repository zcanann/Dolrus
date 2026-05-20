use super::RuntimeGbaEffectGraphStartupAnalysis;
use super::runtime_gba_effect_graph_bulk_memory_plan_import_batches::RuntimeGbaEffectGraphBulkMemoryPlanImportBatches;
use super::runtime_gba_effect_graph_prepared_import_batches::{RuntimeGbaEffectGraphPreparedEntryImportBatch, RuntimeGbaEffectGraphPreparedEntryImportBatches};
use emulation_gba_machine::{
    GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiBulkMemoryPlanImportSummary, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
    GbaMachineArm7tdmiPreparedRegisterEntryImport,
};
use std::sync::Arc;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct RuntimeGbaEffectGraphPreparedPublicationImports {
    bulk_memory_plan_imports: RuntimeGbaEffectGraphBulkMemoryPlanImportBatches,
    prepared_entry_imports: RuntimeGbaEffectGraphPreparedPublicationEntryImportBatches,
}

#[derive(Debug)]
pub(crate) struct RuntimeGbaEffectGraphStartupPreparedPublicationImports<'a> {
    bulk_memory_plan_imports: &'a RuntimeGbaEffectGraphBulkMemoryPlanImportBatches,
    prepared_entry_imports: &'a RuntimeGbaEffectGraphPreparedEntryImportBatches,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct RuntimeGbaEffectGraphPreparedPublicationEntryImportBatches {
    batches: Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]>,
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
            prepared_entry_imports: RuntimeGbaEffectGraphPreparedPublicationEntryImportBatches::from_prepared_entry_imports(
                analysis.static_prepared_entry_imports(),
            ),
        }
    }

    pub(crate) fn as_view(&self) -> RuntimeGbaEffectGraphPreparedPublicationImportView<'_> {
        RuntimeGbaEffectGraphPreparedPublicationImportView::new(&self.bulk_memory_plan_imports, self.prepared_entry_imports.batches())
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

impl RuntimeGbaEffectGraphPreparedPublicationEntryImportBatches {
    fn from_prepared_entry_imports(prepared_entry_imports: &RuntimeGbaEffectGraphPreparedEntryImportBatches) -> Self {
        Self {
            batches: prepared_entry_imports.clone_shared_batches(),
        }
    }

    fn batches(&self) -> &[RuntimeGbaEffectGraphPreparedEntryImportBatch] {
        &self.batches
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
        ),
    > {
        self.prepared_entry_import_batches.iter().map(|batch| {
            (
                batch.static_prepared_register_entry_imports(),
                batch.static_prepared_block_memory_entry_imports(),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        RuntimeGbaEffectGraphBulkMemoryPlanImportBatches, RuntimeGbaEffectGraphPreparedPublicationEntryImportBatches,
        RuntimeGbaEffectGraphPreparedPublicationImportView,
    };
    use crate::{RuntimeGbaEffectGraphPreparedEntryImportBatch, RuntimeGbaEffectGraphPreparedEntryImportBatches};
    use emulation_arm_core::ArmExecutionMode;
    use emulation_gba_machine::{GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport};
    use std::sync::Arc;

    #[test]
    fn prepared_payload_entry_import_batches_preserve_prepared_entry_shards() {
        let first_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1);
        let second_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Arm, 2);
        let first_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_2000, ArmExecutionMode::Thumb, 3);
        let second_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_3000, ArmExecutionMode::Arm, 4);
        let prepared_entry_imports = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_test_batches(vec![
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(vec![first_register_import], Vec::new()),
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(vec![second_register_import], vec![first_memory_import]),
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(Vec::new(), vec![second_memory_import]),
        ]);
        let bulk_memory_plan_imports = RuntimeGbaEffectGraphBulkMemoryPlanImportBatches::default();
        let publication_imports = RuntimeGbaEffectGraphPreparedPublicationImportView::new(&bulk_memory_plan_imports, prepared_entry_imports.batches());
        let prepared_payload_batches = publication_imports
            .prepared_payload_entry_import_batches()
            .collect::<Vec<_>>();

        assert_eq!(prepared_payload_batches.len(), 3);
        assert_eq!(prepared_payload_batches[0].0, &[first_register_import]);
        assert!(prepared_payload_batches[0].1.is_empty());
        assert_eq!(prepared_payload_batches[1].0, &[second_register_import]);
        assert_eq!(prepared_payload_batches[1].1, &[first_memory_import]);
        assert!(prepared_payload_batches[2].0.is_empty());
        assert_eq!(prepared_payload_batches[2].1, &[second_memory_import]);
    }

    #[test]
    fn owned_publication_imports_share_prepared_entry_shard_batches() {
        let register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1);
        let prepared_entry_imports = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_test_batches(vec![
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(vec![register_import], Vec::new()),
        ]);

        let shared_batches = prepared_entry_imports.clone_shared_batches();
        let publication_entry_imports = RuntimeGbaEffectGraphPreparedPublicationEntryImportBatches::from_prepared_entry_imports(&prepared_entry_imports);

        assert!(Arc::ptr_eq(&shared_batches, &publication_entry_imports.batches));
        assert_eq!(
            publication_entry_imports.batches()[0].static_prepared_register_entry_imports(),
            &[register_import]
        );
    }
}
