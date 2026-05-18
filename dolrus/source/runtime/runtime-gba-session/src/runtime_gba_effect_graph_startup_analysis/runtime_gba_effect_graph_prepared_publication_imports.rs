use super::RuntimeGbaEffectGraphStartupAnalysis;
use super::runtime_gba_effect_graph_bulk_memory_plan_import_batches::{
    RuntimeGbaEffectGraphBulkMemoryPlanImportBatches, effect_graph_bulk_memory_plan_imports,
};
use super::runtime_gba_effect_graph_prepared_import_batches::RuntimeGbaEffectGraphPreparedEntryImportBatches;
use emulation_gba_machine::{
    GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct RuntimeGbaEffectGraphPreparedPublicationImports {
    bulk_memory_plan_imports: RuntimeGbaEffectGraphBulkMemoryPlanImportBatches,
    prepared_entry_imports: RuntimeGbaEffectGraphPreparedEntryImportBatches,
}

#[derive(Debug)]
pub(crate) struct RuntimeGbaEffectGraphStartupPreparedPublicationImports<'a> {
    bulk_memory_plan_imports: RuntimeGbaEffectGraphBulkMemoryPlanImportBatches,
    prepared_entry_imports: &'a RuntimeGbaEffectGraphPreparedEntryImportBatches,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RuntimeGbaEffectGraphPreparedPublicationImportView<'a> {
    bulk_memory_plan_imports: &'a RuntimeGbaEffectGraphBulkMemoryPlanImportBatches,
    prepared_entry_imports: &'a RuntimeGbaEffectGraphPreparedEntryImportBatches,
}

impl RuntimeGbaEffectGraphPreparedPublicationImports {
    pub(crate) fn from_startup_analysis(analysis: &RuntimeGbaEffectGraphStartupAnalysis) -> Self {
        Self {
            bulk_memory_plan_imports: effect_graph_bulk_memory_plan_imports(analysis),
            prepared_entry_imports: analysis.static_prepared_entry_imports().clone(),
        }
    }

    pub(crate) fn as_view(&self) -> RuntimeGbaEffectGraphPreparedPublicationImportView<'_> {
        RuntimeGbaEffectGraphPreparedPublicationImportView::new(&self.bulk_memory_plan_imports, &self.prepared_entry_imports)
    }
}

impl<'a> RuntimeGbaEffectGraphStartupPreparedPublicationImports<'a> {
    pub(crate) fn from_startup_analysis(analysis: &'a RuntimeGbaEffectGraphStartupAnalysis) -> Self {
        Self {
            bulk_memory_plan_imports: effect_graph_bulk_memory_plan_imports(analysis),
            prepared_entry_imports: analysis.static_prepared_entry_imports(),
        }
    }

    pub(crate) fn as_view(&self) -> RuntimeGbaEffectGraphPreparedPublicationImportView<'_> {
        RuntimeGbaEffectGraphPreparedPublicationImportView::new(&self.bulk_memory_plan_imports, self.prepared_entry_imports)
    }
}

impl<'a> RuntimeGbaEffectGraphPreparedPublicationImportView<'a> {
    pub(crate) const fn new(
        bulk_memory_plan_imports: &'a RuntimeGbaEffectGraphBulkMemoryPlanImportBatches,
        prepared_entry_imports: &'a RuntimeGbaEffectGraphPreparedEntryImportBatches,
    ) -> Self {
        Self {
            bulk_memory_plan_imports,
            prepared_entry_imports,
        }
    }

    pub(crate) fn bulk_memory_plan_import_batches(self) -> impl Iterator<Item = &'a [GbaMachineArm7tdmiBulkMemoryPlanImport]> {
        self.bulk_memory_plan_imports
            .batches()
            .iter()
            .map(Vec::as_slice)
    }

    pub(crate) fn prepared_payload_entry_import_batches(
        self
    ) -> impl Iterator<
        Item = (
            &'a [GbaMachineArm7tdmiPreparedRegisterEntryImport],
            &'a [GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        ),
    > {
        std::iter::once((
            self.prepared_entry_imports
                .static_prepared_register_entry_imports(),
            self.prepared_entry_imports
                .static_prepared_block_memory_entry_imports(),
        ))
    }
}
