#[cfg(test)]
use super::RuntimeGbaEffectGraphStartupAnalysis;
use super::ordered_survivor_outputs_from_optional_outputs;
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::{
    EffectGraphBulkMemoryPlan, EffectGraphExecutableEffectBlockHandle, EffectGraphExecutableEffectBlockRecord, EffectGraphPreparedMemoryEntryKind,
    EffectGraphPreparedSummaryBundle, EffectInstructionSet,
};
use emulation_gba_machine::{
    GbaMachineArm7tdmiBulkMemoryPlanImport, GbaMachineArm7tdmiBulkMemoryPlanImportSummary, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
};
use rayon::prelude::*;
use std::sync::Arc;

const EFFECT_GRAPH_BULK_PLAN_IMPORT_RANGE_TARGET_BLOCKS: usize = 1024;
const EFFECT_GRAPH_BULK_PLAN_IMPORT_PARALLEL_MIN_RANGES: usize = 2;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct RuntimeGbaEffectGraphBulkMemoryPlanImportBatches {
    batches: Arc<[Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>]>,
    summary: Arc<GbaMachineArm7tdmiBulkMemoryPlanImportSummary>,
}

impl RuntimeGbaEffectGraphBulkMemoryPlanImportBatches {
    #[cfg(test)]
    fn from_batches(mut batches: Vec<Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>>) -> Self {
        batches.retain(|batch| !batch.is_empty());
        Self::from_non_empty_batches(batches.into_boxed_slice())
    }

    fn from_non_empty_batches(batches: Box<[Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>]>) -> Self {
        debug_assert!(batches.iter().all(|batch| !batch.is_empty()));
        let summary = GbaMachineArm7tdmiBulkMemoryPlanImportSummary::from_plan_import_batches(batches.iter().map(Box::as_ref));
        Self {
            batches: Arc::from(batches),
            summary: Arc::new(summary),
        }
    }

    pub(crate) fn batches(&self) -> &[Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>] {
        &self.batches
    }

    pub(crate) fn summary(&self) -> &GbaMachineArm7tdmiBulkMemoryPlanImportSummary {
        &self.summary
    }

    pub(crate) fn with_dense_prefix_plan_imports(
        &self,
        block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    ) -> Self {
        let extra_plan_imports = dense_prefix_plan_imports_from_block_memory_entry_imports(block_memory_entry_imports, self.batches());
        if extra_plan_imports.is_empty() {
            return self.clone();
        }

        let mut batches = self.batches().to_vec();
        batches.push(extra_plan_imports.into_boxed_slice());
        Self::from_non_empty_batches(batches.into_boxed_slice())
    }

    pub(crate) fn appended_with(
        &self,
        trailing_imports: &Self,
    ) -> Self {
        if self.batches().is_empty() {
            return trailing_imports.clone();
        }
        if trailing_imports.batches().is_empty() {
            return self.clone();
        }

        let mut batches = Vec::with_capacity(
            self.batches()
                .len()
                .saturating_add(trailing_imports.batches().len()),
        );
        batches.extend(self.batches().iter().cloned());
        batches.extend(trailing_imports.batches().iter().cloned());
        Self::from_non_empty_batches(batches.into_boxed_slice())
    }
}

#[cfg(test)]
pub(crate) fn effect_graph_bulk_memory_plan_imports(analysis: &RuntimeGbaEffectGraphStartupAnalysis) -> RuntimeGbaEffectGraphBulkMemoryPlanImportBatches {
    effect_graph_bulk_memory_plan_imports_from_prepared_bundles(analysis.arm_linear_prepared_bundle(), analysis.thumb_linear_prepared_bundle())
}

pub(super) fn effect_graph_bulk_memory_plan_imports_from_prepared_bundles(
    arm_linear_prepared_bundle: &EffectGraphPreparedSummaryBundle,
    thumb_linear_prepared_bundle: &EffectGraphPreparedSummaryBundle,
) -> RuntimeGbaEffectGraphBulkMemoryPlanImportBatches {
    let (arm_batches, thumb_batches) = rayon::join(
        || collect_effect_graph_bulk_memory_plan_import_batches(arm_linear_prepared_bundle),
        || collect_effect_graph_bulk_memory_plan_import_batches(thumb_linear_prepared_bundle),
    );
    RuntimeGbaEffectGraphBulkMemoryPlanImportBatches::from_non_empty_batches(combine_bulk_memory_plan_import_batches(arm_batches, thumb_batches))
}

fn combine_bulk_memory_plan_import_batches(
    arm_batches: Box<[Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>]>,
    thumb_batches: Box<[Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>]>,
) -> Box<[Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>]> {
    if arm_batches.is_empty() {
        return thumb_batches;
    }
    if thumb_batches.is_empty() {
        return arm_batches;
    }

    let mut batches = Vec::with_capacity(arm_batches.len().saturating_add(thumb_batches.len()));
    batches.extend(arm_batches.into_vec());
    batches.extend(thumb_batches.into_vec());
    batches.into_boxed_slice()
}

fn collect_effect_graph_bulk_memory_plan_import_batches(
    prepared_bundle: &EffectGraphPreparedSummaryBundle
) -> Box<[Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>]> {
    let bundle = prepared_bundle.summary_bundle();
    let effect_blocks = bundle.executable_effect_blocks();
    if effect_blocks.len() >= EFFECT_GRAPH_BULK_PLAN_IMPORT_RANGE_TARGET_BLOCKS.saturating_mul(EFFECT_GRAPH_BULK_PLAN_IMPORT_PARALLEL_MIN_RANGES) {
        let batch_outputs = effect_blocks
            .par_chunks(EFFECT_GRAPH_BULK_PLAN_IMPORT_RANGE_TARGET_BLOCKS)
            .enumerate()
            .map(|(range_index, effect_block_range)| {
                let first_effect_block_index = range_index.saturating_mul(EFFECT_GRAPH_BULK_PLAN_IMPORT_RANGE_TARGET_BLOCKS);
                collect_effect_graph_bulk_memory_plan_imports_from_blocks(prepared_bundle, first_effect_block_index, effect_block_range)
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        return ordered_survivor_outputs_from_optional_outputs(batch_outputs);
    }

    match collect_effect_graph_bulk_memory_plan_imports_from_blocks(prepared_bundle, 0, effect_blocks) {
        Some(batch) => Box::new([batch]),
        None => Box::default(),
    }
}

fn collect_effect_graph_bulk_memory_plan_imports_from_blocks(
    prepared_bundle: &EffectGraphPreparedSummaryBundle,
    first_effect_block_index: usize,
    effect_blocks: &[EffectGraphExecutableEffectBlockRecord],
) -> Option<Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>> {
    let mut imports = None;
    let bulk_memory_plans = prepared_bundle.bulk_memory_plans();
    for (local_effect_block_index, effect_block) in effect_blocks.iter().copied().enumerate() {
        let Some(execution_mode) = effect_instruction_set_execution_mode(effect_block.instruction_set()) else {
            continue;
        };
        let Ok(instruction_address) = u32::try_from(effect_block.entry_address()) else {
            continue;
        };
        let Ok(effect_block_index) = u32::try_from(first_effect_block_index.saturating_add(local_effect_block_index)) else {
            continue;
        };
        let plan = *bulk_memory_plans.plan(bulk_memory_plans.plan_handle_for_effect_block(EffectGraphExecutableEffectBlockHandle::new(effect_block_index)));
        if plan.is_noop() {
            continue;
        }
        let plan_import = GbaMachineArm7tdmiBulkMemoryPlanImport::new(instruction_address, execution_mode, plan);
        imports.get_or_insert_with(Vec::new).push(plan_import);
    }
    imports.map(Vec::into_boxed_slice)
}

fn dense_prefix_plan_imports_from_block_memory_entry_imports(
    block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    existing_plan_import_batches: &[Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>],
) -> Vec<GbaMachineArm7tdmiBulkMemoryPlanImport> {
    let mut plan_imports = Vec::new();
    for entry_import in block_memory_entry_imports.iter().copied() {
        if entry_import.kind() != EffectGraphPreparedMemoryEntryKind::DenseMemory {
            continue;
        }
        if existing_plan_import_batches_contain(existing_plan_import_batches, entry_import.instruction_address(), entry_import.execution_mode()) {
            continue;
        }
        let Some(plan) = EffectGraphBulkMemoryPlan::from_dense_memory_layout(entry_import.memory_effect_layout()) else {
            continue;
        };
        plan_imports.push(GbaMachineArm7tdmiBulkMemoryPlanImport::new(
            entry_import.instruction_address(),
            entry_import.execution_mode(),
            plan,
        ));
    }
    plan_imports
}

fn existing_plan_import_batches_contain(
    existing_plan_import_batches: &[Box<[GbaMachineArm7tdmiBulkMemoryPlanImport]>],
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
) -> bool {
    existing_plan_import_batches.iter().any(|batch| {
        batch
            .iter()
            .any(|plan_import| plan_import.instruction_address() == instruction_address && plan_import.execution_mode() == execution_mode)
    })
}

fn effect_instruction_set_execution_mode(instruction_set: EffectInstructionSet) -> Option<ArmExecutionMode> {
    match instruction_set {
        EffectInstructionSet::ARM7TDMI_ARM => Some(ArmExecutionMode::Arm),
        EffectInstructionSet::ARM7TDMI_THUMB => Some(ArmExecutionMode::Thumb),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        RuntimeGbaEffectGraphBulkMemoryPlanImportBatches, combine_bulk_memory_plan_import_batches, effect_graph_bulk_memory_plan_imports,
        effect_graph_bulk_memory_plan_imports_from_prepared_bundles,
    };
    use crate::build_runtime_gba_effect_graph_startup_analysis;
    use emulation_arm_core::ArmExecutionMode;
    use emulation_common_effect_graph_representations::{EffectGraphBulkMemoryPlan, EffectGraphBulkMemoryPlanKind, EffectGraphPreparedVectorLaneKind};
    use emulation_gba_machine::GbaMachineArm7tdmiBulkMemoryPlanImport;
    use std::sync::Arc;

    #[test]
    fn effect_graph_bulk_memory_plan_imports_include_prepared_dense_plans() {
        let mut rom_bytes = vec![0u8; 16];
        rom_bytes[0..4].copy_from_slice(&0xE581_2000u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE581_2004u32.to_le_bytes());
        rom_bytes[8..12].copy_from_slice(&0xE581_2008u32.to_le_bytes());
        rom_bytes[12..16].copy_from_slice(&0xE581_200Cu32.to_le_bytes());
        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));

        let imports = effect_graph_bulk_memory_plan_imports(&analysis);
        let mut plan_imports = imports.batches().iter().flat_map(|batch| batch.iter().copied());
        let plan_import = plan_imports.next().expect("dense plan import");

        assert!(plan_imports.next().is_none());
        assert_eq!(plan_import.instruction_address(), 0x0800_0000);
        assert_eq!(plan_import.execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(plan_import.plan().kind(), EffectGraphBulkMemoryPlanKind::Fill);
        assert_eq!(plan_import.plan().vector_lane_plan().kind(), EffectGraphPreparedVectorLaneKind::Fill);
    }

    #[test]
    fn effect_graph_bulk_memory_plan_imports_include_dense_prefix_plans() {
        let mut rom_bytes = vec![0u8; 12];
        rom_bytes[0..4].copy_from_slice(&0xE492_3004u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE480_3004u32.to_le_bytes());
        rom_bytes[8..12].copy_from_slice(&0xE150_0001u32.to_le_bytes());
        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));

        let imports =
            effect_graph_bulk_memory_plan_imports_from_prepared_bundles(analysis.arm_linear_prepared_bundle(), analysis.thumb_linear_prepared_bundle())
                .with_dense_prefix_plan_imports(analysis.static_prepared_block_memory_entry_imports());
        let mut plan_imports = imports.batches().iter().flat_map(|batch| batch.iter().copied());
        let plan_import = plan_imports.next().expect("dense prefix copy plan import");

        assert!(plan_imports.next().is_none());
        assert_eq!(plan_import.instruction_address(), 0x0800_0000);
        assert_eq!(plan_import.execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(plan_import.plan().kind(), EffectGraphBulkMemoryPlanKind::Copy);
        assert_eq!(plan_import.plan().transfer_byte_count(), 4);
    }

    #[test]
    fn effect_graph_bulk_memory_plan_import_batches_drop_empty_batches() {
        let plan_import = GbaMachineArm7tdmiBulkMemoryPlanImport::new(0x0800_1000, ArmExecutionMode::Arm, EffectGraphBulkMemoryPlan::default());

        let imports = RuntimeGbaEffectGraphBulkMemoryPlanImportBatches::from_batches(vec![
            Vec::<GbaMachineArm7tdmiBulkMemoryPlanImport>::new().into_boxed_slice(),
            vec![plan_import].into_boxed_slice(),
            Vec::<GbaMachineArm7tdmiBulkMemoryPlanImport>::new().into_boxed_slice(),
        ]);

        assert_eq!(imports.batches().len(), 1);
        assert_eq!(imports.batches()[0].as_ref(), &[plan_import]);
    }

    #[test]
    fn combine_bulk_memory_plan_import_batches_passes_through_non_empty_side() {
        let plan_import = GbaMachineArm7tdmiBulkMemoryPlanImport::new(0x0800_1000, ArmExecutionMode::Arm, EffectGraphBulkMemoryPlan::default());
        let thumb_batches = vec![vec![plan_import].into_boxed_slice()].into_boxed_slice();
        let thumb_batch_pointer = thumb_batches.as_ptr();

        let combined_batches = combine_bulk_memory_plan_import_batches(Box::default(), thumb_batches);

        assert_eq!(combined_batches.as_ptr(), thumb_batch_pointer);
        assert_eq!(combined_batches.len(), 1);
        assert_eq!(combined_batches[0].as_ref(), &[plan_import]);
    }

    #[test]
    fn cloned_bulk_memory_plan_import_batches_share_batch_storage() {
        let plan_import = GbaMachineArm7tdmiBulkMemoryPlanImport::new(0x0800_1000, ArmExecutionMode::Arm, EffectGraphBulkMemoryPlan::default());
        let imports = RuntimeGbaEffectGraphBulkMemoryPlanImportBatches::from_batches(vec![vec![plan_import].into_boxed_slice()]);

        let cloned_imports = imports.clone();

        assert!(Arc::ptr_eq(&imports.batches, &cloned_imports.batches));
        assert!(Arc::ptr_eq(&imports.summary, &cloned_imports.summary));
        assert_eq!(cloned_imports.batches()[0].as_ref(), &[plan_import]);
    }

    #[test]
    fn appended_bulk_memory_plan_import_batches_preserve_order() {
        let first_plan_import = GbaMachineArm7tdmiBulkMemoryPlanImport::new(0x0800_1000, ArmExecutionMode::Arm, EffectGraphBulkMemoryPlan::default());
        let second_plan_import = GbaMachineArm7tdmiBulkMemoryPlanImport::new(0x0800_2000, ArmExecutionMode::Thumb, EffectGraphBulkMemoryPlan::default());
        let first_imports = RuntimeGbaEffectGraphBulkMemoryPlanImportBatches::from_batches(vec![vec![first_plan_import].into_boxed_slice()]);
        let second_imports = RuntimeGbaEffectGraphBulkMemoryPlanImportBatches::from_batches(vec![vec![second_plan_import].into_boxed_slice()]);

        let appended_imports = first_imports.appended_with(&second_imports);

        assert_eq!(appended_imports.batches().len(), 2);
        assert_eq!(appended_imports.batches()[0].as_ref(), &[first_plan_import]);
        assert_eq!(appended_imports.batches()[1].as_ref(), &[second_plan_import]);
        assert_eq!(appended_imports.summary().plan_import_count(), 2);
    }

    #[test]
    fn bulk_memory_plan_import_batches_cache_summary() {
        let mut rom_bytes = vec![0u8; 16];
        rom_bytes[0..4].copy_from_slice(&0xE581_2000u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE581_2004u32.to_le_bytes());
        rom_bytes[8..12].copy_from_slice(&0xE581_2008u32.to_le_bytes());
        rom_bytes[12..16].copy_from_slice(&0xE581_200Cu32.to_le_bytes());
        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = effect_graph_bulk_memory_plan_imports(&analysis);

        assert_eq!(imports.summary().plan_import_count(), 1);
    }
}
