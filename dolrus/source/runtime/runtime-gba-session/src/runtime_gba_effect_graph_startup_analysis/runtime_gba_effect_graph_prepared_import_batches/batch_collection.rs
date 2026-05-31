use super::control_imports::static_prepared_control_entry_import_from_branch_only_block;
use super::memory_imports::{
    for_each_static_prepared_direct_memory_suffix_entry_import_from_dense_block, static_prepared_block_memory_entry_import_from_block,
    static_prepared_direct_memory_entry_import_with_adjacent_register_suffix,
};
use super::package_stats::{RuntimeGbaEffectGraphPreparedPackageCandidate, RuntimeGbaEffectGraphPreparedPackageStats};
use super::register_imports::{
    for_each_static_prepared_register_suffix_entry_import_from_memory_block,
    for_each_static_prepared_register_suffix_entry_import_from_non_optimizable_register_block, static_prepared_register_entry_import_from_block,
    static_prepared_register_prefix_entry_import_from_memory_block,
};
use super::sorting::{execution_mode_rank, prepared_control_entry_kind_rank, prepared_memory_entry_kind_rank};
use super::sorting::{
    merge_static_prepared_block_memory_entry_imports_in_scratch, merge_static_prepared_control_entry_imports_in_scratch,
    merge_static_prepared_register_entry_imports_in_scratch,
};
use super::thumb_specials::{collect_static_thumb_seeded_special_block_memory_entry_imports, collect_static_thumb_special_block_memory_entry_imports};
use crate::runtime_gba_effect_graph_startup_analysis::{
    RuntimeGbaEffectGraphStartupBuildScratch, gba_effect_graph_import_partitioning, ordered_survivor_outputs_from_optional_outputs,
};
use common_types::ScratchVec;
use emulation_common_effect_graph_representations::{EffectGraphBlock, EffectGraphBuildReport, EffectGraphExecutableRegion, EffectGraphPreparedExitContract};
use emulation_gba_machine::{
    GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedControlEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport,
};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

type PreparedEntryAddressKey = (u32, u8);
type PreparedRegisterEntryImportKey = (u32, u8);
type PreparedBlockMemoryEntryImportKey = (u32, u8, u8);
type PreparedControlEntryImportKey = (u32, u8, u8);
const PARALLEL_PREPARED_ENTRY_IMPORT_FILTER_MIN_RAW_OUTPUT_COUNT: usize = 2;
const PARALLEL_PREPARED_ENTRY_IMPORT_FIRST_EMISSION_MIN_RAW_OUTPUT_COUNT: usize = 2;
const UNSEEN_PREPARED_ENTRY_IMPORT_RAW_OUTPUT_INDEX: usize = usize::MAX;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphPreparedEntryImportBatch {
    static_prepared_register_entry_imports: Box<[GbaMachineArm7tdmiPreparedRegisterEntryImport]>,
    static_prepared_block_memory_entry_imports: Box<[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport]>,
    static_prepared_control_entry_imports: Box<[GbaMachineArm7tdmiPreparedControlEntryImport]>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphPreparedEntryImportBatches {
    batches: Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]>,
    selected_package_batches: Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]>,
    static_prepared_register_entry_imports: Arc<[GbaMachineArm7tdmiPreparedRegisterEntryImport]>,
    static_prepared_block_memory_entry_imports: Arc<[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport]>,
    static_prepared_control_entry_imports: Arc<[GbaMachineArm7tdmiPreparedControlEntryImport]>,
    package_stats: RuntimeGbaEffectGraphPreparedPackageStats,
}

impl RuntimeGbaEffectGraphPreparedEntryImportBatch {
    #[cfg(test)]
    pub(crate) fn from_test_import_vectors(
        static_prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
        static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
    ) -> Self {
        Self::from_test_import_vectors_with_control(static_prepared_register_entry_imports, static_prepared_block_memory_entry_imports, Vec::new())
    }

    #[cfg(test)]
    pub(crate) fn from_test_import_vectors_with_control(
        static_prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
        static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
        static_prepared_control_entry_imports: Vec<GbaMachineArm7tdmiPreparedControlEntryImport>,
    ) -> Self {
        Self {
            static_prepared_register_entry_imports: static_prepared_register_entry_imports.into_boxed_slice(),
            static_prepared_block_memory_entry_imports: static_prepared_block_memory_entry_imports.into_boxed_slice(),
            static_prepared_control_entry_imports: static_prepared_control_entry_imports.into_boxed_slice(),
        }
    }

    pub fn static_prepared_register_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedRegisterEntryImport] {
        &self.static_prepared_register_entry_imports
    }

    pub fn static_prepared_block_memory_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport] {
        &self.static_prepared_block_memory_entry_imports
    }

    pub fn static_prepared_control_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedControlEntryImport] {
        &self.static_prepared_control_entry_imports
    }

    pub fn is_empty(&self) -> bool {
        self.static_prepared_register_entry_imports.is_empty()
            && self.static_prepared_block_memory_entry_imports.is_empty()
            && self.static_prepared_control_entry_imports.is_empty()
    }
}

impl RuntimeGbaEffectGraphPreparedEntryImportBatches {
    fn from_raw_outputs(
        raw_outputs: RuntimeGbaEffectGraphPreparedImportRawOutputs,
        expected_register_count: usize,
        expected_block_memory_count: usize,
        scratch: &mut RuntimeGbaEffectGraphPreparedImportScratch,
    ) -> Self {
        scratch.reset(
            expected_register_count.max(raw_outputs.register_entry_import_count),
            expected_block_memory_count.max(raw_outputs.block_memory_entry_import_count),
            raw_outputs.control_entry_import_count,
        );
        for output in raw_outputs.outputs.iter() {
            scratch.append_copy(output);
        }
        let merged_output = scratch.freeze_merged();
        let selected_package_batches = selected_package_batches_from_raw_outputs(&raw_outputs, &merged_output);
        let batches = filtered_batches_from_raw_outputs(raw_outputs.outputs, &merged_output);
        let (static_prepared_register_entry_imports, static_prepared_block_memory_entry_imports, static_prepared_control_entry_imports) =
            merged_output.into_import_slices();

        Self {
            batches: batches.into(),
            selected_package_batches: selected_package_batches.into(),
            static_prepared_register_entry_imports: static_prepared_register_entry_imports.into(),
            static_prepared_block_memory_entry_imports: static_prepared_block_memory_entry_imports.into(),
            static_prepared_control_entry_imports: static_prepared_control_entry_imports.into(),
            package_stats: RuntimeGbaEffectGraphPreparedPackageStats::from_candidates(&raw_outputs.package_candidates),
        }
    }

    #[cfg(test)]
    pub(crate) fn from_test_batches(mut batches: Vec<RuntimeGbaEffectGraphPreparedEntryImportBatch>) -> Self {
        batches.retain(|batch| !batch.is_empty());
        let package_candidates: Vec<RuntimeGbaEffectGraphPreparedPackageCandidate> = batches
            .iter()
            .filter_map(|batch| {
                RuntimeGbaEffectGraphPreparedPackageCandidate::from_import_slices(
                    batch.static_prepared_register_entry_imports(),
                    batch.static_prepared_block_memory_entry_imports(),
                    batch.static_prepared_control_entry_imports(),
                )
            })
            .collect();
        let package_stats = RuntimeGbaEffectGraphPreparedPackageStats::from_candidates(&package_candidates);
        let selected_package_batches = selected_package_batches_from_batches(&batches, &package_candidates);
        let static_prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport> = batches
            .iter()
            .flat_map(RuntimeGbaEffectGraphPreparedEntryImportBatch::static_prepared_register_entry_imports)
            .copied()
            .collect();
        let static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> = batches
            .iter()
            .flat_map(RuntimeGbaEffectGraphPreparedEntryImportBatch::static_prepared_block_memory_entry_imports)
            .copied()
            .collect();
        let static_prepared_control_entry_imports: Vec<GbaMachineArm7tdmiPreparedControlEntryImport> = batches
            .iter()
            .flat_map(RuntimeGbaEffectGraphPreparedEntryImportBatch::static_prepared_control_entry_imports)
            .copied()
            .collect();

        Self {
            batches: batches.into(),
            selected_package_batches: selected_package_batches.into(),
            static_prepared_register_entry_imports: static_prepared_register_entry_imports.into(),
            static_prepared_block_memory_entry_imports: static_prepared_block_memory_entry_imports.into(),
            static_prepared_control_entry_imports: static_prepared_control_entry_imports.into(),
            package_stats,
        }
    }

    pub fn batches(&self) -> &[RuntimeGbaEffectGraphPreparedEntryImportBatch] {
        &self.batches
    }

    pub(in crate::runtime_gba_effect_graph_startup_analysis) fn clone_shared_batches(&self) -> Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]> {
        Arc::clone(&self.batches)
    }

    pub(crate) fn clone_shared_selected_package_batches_up_to_instruction_budget(
        &self,
        instruction_budget: u64,
    ) -> Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]> {
        if instruction_budget == 0 || self.selected_package_batches.is_empty() {
            return Arc::default();
        }

        let mut selected_instruction_count = 0_u64;
        let capped_batches: Vec<_> = self
            .selected_package_batches
            .iter()
            .take_while(|batch| {
                let batch_instruction_count = prepared_entry_import_batch_instruction_count(batch);
                let fits_budget = selected_instruction_count.saturating_add(batch_instruction_count) <= instruction_budget;
                if fits_budget {
                    selected_instruction_count = selected_instruction_count.saturating_add(batch_instruction_count);
                }
                fits_budget
            })
            .cloned()
            .collect();

        if capped_batches.len() == self.selected_package_batches.len() {
            return Arc::clone(&self.selected_package_batches);
        }

        capped_batches.into()
    }

    pub fn selected_package_batches(&self) -> &[RuntimeGbaEffectGraphPreparedEntryImportBatch] {
        &self.selected_package_batches
    }

    pub(crate) fn clone_shared_batches_containing_seed_addresses(
        &self,
        arm_seed_addresses: &[u64],
        thumb_seed_addresses: &[u64],
    ) -> Arc<[RuntimeGbaEffectGraphPreparedEntryImportBatch]> {
        if arm_seed_addresses.is_empty() && thumb_seed_addresses.is_empty() {
            return Arc::default();
        }

        self.batches
            .iter()
            .filter(|batch| prepared_entry_import_batch_contains_seed_address(batch, arm_seed_addresses, thumb_seed_addresses))
            .cloned()
            .collect()
    }

    pub fn static_prepared_register_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedRegisterEntryImport] {
        &self.static_prepared_register_entry_imports
    }

    pub fn static_prepared_block_memory_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport] {
        &self.static_prepared_block_memory_entry_imports
    }

    pub fn static_prepared_control_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedControlEntryImport] {
        &self.static_prepared_control_entry_imports
    }

    pub const fn package_stats(&self) -> RuntimeGbaEffectGraphPreparedPackageStats {
        self.package_stats
    }
}

fn prepared_entry_import_batch_instruction_count(batch: &RuntimeGbaEffectGraphPreparedEntryImportBatch) -> u64 {
    batch
        .static_prepared_register_entry_imports()
        .iter()
        .map(|entry_import| u64::from(entry_import.op_count()))
        .chain(
            batch
                .static_prepared_block_memory_entry_imports()
                .iter()
                .map(|entry_import| u64::from(entry_import.op_count())),
        )
        .chain(
            batch
                .static_prepared_control_entry_imports()
                .iter()
                .map(|entry_import| u64::from(entry_import.instruction_count())),
        )
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
fn selected_package_batches_from_batches(
    batches: &[RuntimeGbaEffectGraphPreparedEntryImportBatch],
    candidates: &[RuntimeGbaEffectGraphPreparedPackageCandidate],
) -> Box<[RuntimeGbaEffectGraphPreparedEntryImportBatch]> {
    RuntimeGbaEffectGraphPreparedPackageStats::selected_candidate_indices(candidates)
        .into_vec()
        .into_iter()
        .filter_map(|candidate_index| batches.get(candidate_index).cloned())
        .collect()
}

fn selected_package_batches_from_raw_outputs(
    raw_outputs: &RuntimeGbaEffectGraphPreparedImportRawOutputs,
    merged_output: &RuntimeGbaEffectGraphPreparedImportOutput,
) -> Box<[RuntimeGbaEffectGraphPreparedEntryImportBatch]> {
    let selected_candidate_indices = RuntimeGbaEffectGraphPreparedPackageStats::selected_candidate_indices(&raw_outputs.package_candidates);
    if selected_candidate_indices.is_empty() {
        return Box::default();
    }
    let selected_import_keys = RuntimeGbaEffectGraphSelectedImportKeys::from_selected_imports(
        merged_output.static_prepared_register_entry_imports(),
        merged_output.static_prepared_block_memory_entry_imports(),
        merged_output.static_prepared_control_entry_imports(),
    );
    let selected_import_dominance =
        RuntimeGbaEffectGraphSelectedImportDominance::from_selected_imports(merged_output.static_prepared_block_memory_entry_imports());
    let mut emitted_register_entry_keys = HashSet::new();
    let mut emitted_block_memory_entry_keys = HashSet::new();
    let mut emitted_control_entry_keys = HashSet::new();

    let mut selected_candidate_positions = selected_candidate_indices
        .iter()
        .copied()
        .enumerate()
        .map(|(selected_position, candidate_index)| (candidate_index, selected_position))
        .collect::<Vec<_>>();
    selected_candidate_positions.sort_unstable_by_key(|(candidate_index, _)| *candidate_index);

    let mut selected_batches_by_position = Vec::with_capacity(selected_candidate_indices.len());
    selected_batches_by_position.resize_with(selected_candidate_indices.len(), || None);
    let mut package_candidate_index = 0usize;
    let mut selected_candidate_position_index = 0usize;
    for output in raw_outputs.outputs.iter() {
        for package_descriptor in output.package_descriptors() {
            let Some((selected_candidate_index, selected_position)) = selected_candidate_positions
                .get(selected_candidate_position_index)
                .copied()
            else {
                break;
            };
            if selected_candidate_index == package_candidate_index {
                let batch = package_descriptor.batch_from_output(output);
                selected_batches_by_position[selected_position] = filtered_selected_package_batch(
                    batch,
                    merged_output,
                    &selected_import_keys,
                    &selected_import_dominance,
                    &mut emitted_register_entry_keys,
                    &mut emitted_block_memory_entry_keys,
                    &mut emitted_control_entry_keys,
                );
                selected_candidate_position_index = selected_candidate_position_index.saturating_add(1);
            }
            package_candidate_index = package_candidate_index.saturating_add(1);
        }
    }

    selected_batches_by_position.into_iter().flatten().collect()
}

fn filtered_selected_package_batch(
    batch: RuntimeGbaEffectGraphPreparedEntryImportBatch,
    merged_output: &RuntimeGbaEffectGraphPreparedImportOutput,
    selected_import_keys: &RuntimeGbaEffectGraphSelectedImportKeys,
    selected_import_dominance: &RuntimeGbaEffectGraphSelectedImportDominance,
    emitted_register_entry_keys: &mut HashSet<PreparedRegisterEntryImportKey>,
    emitted_block_memory_entry_keys: &mut HashSet<PreparedBlockMemoryEntryImportKey>,
    emitted_control_entry_keys: &mut HashSet<PreparedControlEntryImportKey>,
) -> Option<RuntimeGbaEffectGraphPreparedEntryImportBatch> {
    let selected_register_imports = merged_output.static_prepared_register_entry_imports();
    let selected_block_memory_imports = merged_output.static_prepared_block_memory_entry_imports();
    let selected_control_imports = merged_output.static_prepared_control_entry_imports();
    let mut selected_register_search_start = 0usize;
    let mut previous_register_entry_import_key = None;
    let mut static_prepared_register_entry_imports = Vec::with_capacity(initial_prepared_import_capacity(batch.static_prepared_register_entry_imports.len()));
    let mut static_prepared_block_memory_entry_imports =
        Vec::with_capacity(initial_prepared_import_capacity(batch.static_prepared_block_memory_entry_imports.len()));
    for entry_import in batch.static_prepared_register_entry_imports.iter().copied() {
        if let Some(selected_block_memory_index) = selected_import_dominance.block_memory_entry_index_for_register_import(entry_import) {
            let selected_import = selected_block_memory_imports[selected_block_memory_index];
            if emitted_block_memory_entry_keys.insert(prepared_block_memory_entry_import_key(selected_import)) {
                static_prepared_block_memory_entry_imports.push(selected_import);
            }
            continue;
        }
        if let Some(selected_index) = selected_register_entry_import_index_from_cursor(
            selected_import_keys.register_entry_import_keys(),
            entry_import,
            &mut selected_register_search_start,
            &mut previous_register_entry_import_key,
        ) {
            let selected_import = selected_register_imports[selected_index];
            if emitted_register_entry_keys.insert(prepared_register_entry_import_key(selected_import)) {
                static_prepared_register_entry_imports.push(selected_import);
            }
        }
    }
    let mut selected_block_memory_search_start = 0usize;
    let mut previous_block_memory_entry_import_key = None;
    static_prepared_block_memory_entry_imports.extend(
        batch
            .static_prepared_block_memory_entry_imports
            .iter()
            .copied()
            .filter_map(|entry_import| {
                selected_block_memory_entry_import_index_from_cursor(
                    selected_import_keys.block_memory_entry_import_keys(),
                    entry_import,
                    &mut selected_block_memory_search_start,
                    &mut previous_block_memory_entry_import_key,
                )
                .map(|selected_index| selected_block_memory_imports[selected_index])
                .filter(|selected_import| emitted_block_memory_entry_keys.insert(prepared_block_memory_entry_import_key(*selected_import)))
            }),
    );
    let mut selected_control_search_start = 0usize;
    let mut previous_control_entry_import_key = None;
    let static_prepared_control_entry_imports = batch
        .static_prepared_control_entry_imports
        .iter()
        .copied()
        .filter_map(|entry_import| {
            selected_control_entry_import_index_from_cursor(
                selected_import_keys.control_entry_import_keys(),
                entry_import,
                &mut selected_control_search_start,
                &mut previous_control_entry_import_key,
            )
            .map(|selected_index| selected_control_imports[selected_index])
            .filter(|selected_import| emitted_control_entry_keys.insert(prepared_control_entry_import_key(*selected_import)))
        })
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let batch = RuntimeGbaEffectGraphPreparedEntryImportBatch {
        static_prepared_register_entry_imports: static_prepared_register_entry_imports.into_boxed_slice(),
        static_prepared_block_memory_entry_imports: static_prepared_block_memory_entry_imports.into_boxed_slice(),
        static_prepared_control_entry_imports,
    };
    (!batch.is_empty()).then_some(batch)
}

#[derive(Debug, Default)]
pub(super) struct RuntimeGbaEffectGraphPreparedImportRawOutputs {
    outputs: Box<[RuntimeGbaEffectGraphPreparedImportOutput]>,
    register_entry_import_count: usize,
    block_memory_entry_import_count: usize,
    control_entry_import_count: usize,
    package_candidates: Box<[RuntimeGbaEffectGraphPreparedPackageCandidate]>,
}

impl RuntimeGbaEffectGraphPreparedImportRawOutputs {
    pub(super) fn from_outputs(outputs: Box<[RuntimeGbaEffectGraphPreparedImportOutput]>) -> Self {
        let mut raw_outputs = Self::with_capacity(outputs.len());
        raw_outputs.extend(outputs);
        raw_outputs.finish()
    }

    pub(super) fn from_optional_outputs(optional_outputs: Box<[Option<RuntimeGbaEffectGraphPreparedImportOutput>]>) -> Self {
        let mut raw_outputs = Self::with_capacity(optional_outputs.len());
        for optional_output in optional_outputs {
            if let Some(output) = optional_output {
                raw_outputs.push(output);
            }
        }
        raw_outputs.finish()
    }

    #[cfg(test)]
    pub(super) fn outputs(&self) -> &[RuntimeGbaEffectGraphPreparedImportOutput] {
        &self.outputs
    }

    fn is_empty(&self) -> bool {
        self.outputs.is_empty()
    }

    fn with_capacity(output_count: usize) -> RuntimeGbaEffectGraphPreparedImportRawOutputBuilder {
        RuntimeGbaEffectGraphPreparedImportRawOutputBuilder {
            outputs: Vec::with_capacity(output_count),
            register_entry_import_count: 0,
            block_memory_entry_import_count: 0,
            control_entry_import_count: 0,
            package_candidates: Vec::with_capacity(output_count),
        }
    }
}

#[derive(Debug)]
struct RuntimeGbaEffectGraphPreparedImportRawOutputBuilder {
    outputs: Vec<RuntimeGbaEffectGraphPreparedImportOutput>,
    register_entry_import_count: usize,
    block_memory_entry_import_count: usize,
    control_entry_import_count: usize,
    package_candidates: Vec<RuntimeGbaEffectGraphPreparedPackageCandidate>,
}

impl RuntimeGbaEffectGraphPreparedImportRawOutputBuilder {
    fn extend(
        &mut self,
        outputs: impl IntoIterator<Item = RuntimeGbaEffectGraphPreparedImportOutput>,
    ) {
        for output in outputs {
            self.push(output);
        }
    }

    fn extend_raw_outputs(
        &mut self,
        raw_outputs: RuntimeGbaEffectGraphPreparedImportRawOutputs,
    ) {
        self.register_entry_import_count = self
            .register_entry_import_count
            .saturating_add(raw_outputs.register_entry_import_count);
        self.block_memory_entry_import_count = self
            .block_memory_entry_import_count
            .saturating_add(raw_outputs.block_memory_entry_import_count);
        self.control_entry_import_count = self
            .control_entry_import_count
            .saturating_add(raw_outputs.control_entry_import_count);
        self.package_candidates.extend(raw_outputs.package_candidates);
        self.outputs.extend(raw_outputs.outputs);
    }

    fn push(
        &mut self,
        output: RuntimeGbaEffectGraphPreparedImportOutput,
    ) {
        if output.is_empty() {
            return;
        }
        self.register_entry_import_count = self
            .register_entry_import_count
            .saturating_add(output.register_entry_import_count());
        self.block_memory_entry_import_count = self
            .block_memory_entry_import_count
            .saturating_add(output.block_memory_entry_import_count());
        self.control_entry_import_count = self
            .control_entry_import_count
            .saturating_add(output.control_entry_import_count());
        self.package_candidates.extend(output.package_candidates());
        self.outputs.push(output);
    }

    fn finish(self) -> RuntimeGbaEffectGraphPreparedImportRawOutputs {
        RuntimeGbaEffectGraphPreparedImportRawOutputs {
            outputs: self.outputs.into_boxed_slice(),
            register_entry_import_count: self.register_entry_import_count,
            block_memory_entry_import_count: self.block_memory_entry_import_count,
            control_entry_import_count: self.control_entry_import_count,
            package_candidates: self.package_candidates.into_boxed_slice(),
        }
    }
}

#[derive(Debug, Default)]
struct RuntimeGbaEffectGraphPreparedImportRawOutputSelection {
    raw_output_index: usize,
    selected_register_entry_import_indices: Box<[usize]>,
    selected_block_memory_entry_import_indices: Box<[usize]>,
    selected_control_entry_import_indices: Box<[usize]>,
}

impl RuntimeGbaEffectGraphPreparedImportRawOutputSelection {
    fn is_empty(&self) -> bool {
        self.selected_register_entry_import_indices.is_empty()
            && self.selected_block_memory_entry_import_indices.is_empty()
            && self.selected_control_entry_import_indices.is_empty()
    }
}

#[derive(Debug, Default)]
struct RuntimeGbaEffectGraphSelectedImportKeys {
    register_entry_import_keys: Box<[PreparedRegisterEntryImportKey]>,
    block_memory_entry_import_keys: Box<[PreparedBlockMemoryEntryImportKey]>,
    control_entry_import_keys: Box<[PreparedControlEntryImportKey]>,
}

impl RuntimeGbaEffectGraphSelectedImportKeys {
    fn from_selected_imports(
        selected_register_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        selected_block_memory_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        selected_control_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    ) -> Self {
        Self {
            register_entry_import_keys: selected_register_imports
                .iter()
                .copied()
                .map(prepared_register_entry_import_key)
                .collect(),
            block_memory_entry_import_keys: selected_block_memory_imports
                .iter()
                .copied()
                .map(prepared_block_memory_entry_import_key)
                .collect(),
            control_entry_import_keys: selected_control_imports
                .iter()
                .copied()
                .map(prepared_control_entry_import_key)
                .collect(),
        }
    }

    fn register_entry_import_keys(&self) -> &[PreparedRegisterEntryImportKey] {
        &self.register_entry_import_keys
    }

    fn block_memory_entry_import_keys(&self) -> &[PreparedBlockMemoryEntryImportKey] {
        &self.block_memory_entry_import_keys
    }

    fn control_entry_import_keys(&self) -> &[PreparedControlEntryImportKey] {
        &self.control_entry_import_keys
    }
}

#[derive(Debug, Default)]
struct RuntimeGbaEffectGraphSelectedImportDominance {
    block_memory_entry_indices_by_address: HashMap<PreparedEntryAddressKey, usize>,
}

impl RuntimeGbaEffectGraphSelectedImportDominance {
    fn from_selected_imports(selected_block_memory_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport]) -> Self {
        let mut block_memory_entry_indices_by_address = HashMap::with_capacity(selected_block_memory_imports.len());
        for (selected_index, entry_import) in selected_block_memory_imports.iter().copied().enumerate() {
            block_memory_entry_indices_by_address
                .entry(prepared_block_memory_entry_address_key(entry_import))
                .or_insert(selected_index);
        }
        Self {
            block_memory_entry_indices_by_address,
        }
    }

    fn block_memory_entry_index_for_register_import(
        &self,
        entry_import: GbaMachineArm7tdmiPreparedRegisterEntryImport,
    ) -> Option<usize> {
        self.block_memory_entry_indices_by_address
            .get(&prepared_register_entry_address_key(entry_import))
            .copied()
    }
}

fn filtered_batches_from_raw_outputs(
    raw_outputs: Box<[RuntimeGbaEffectGraphPreparedImportOutput]>,
    merged_output: &RuntimeGbaEffectGraphPreparedImportOutput,
) -> Box<[RuntimeGbaEffectGraphPreparedEntryImportBatch]> {
    let selected_register_imports = merged_output.static_prepared_register_entry_imports();
    let selected_block_memory_imports = merged_output.static_prepared_block_memory_entry_imports();
    let selected_control_imports = merged_output.static_prepared_control_entry_imports();
    let selected_import_keys =
        RuntimeGbaEffectGraphSelectedImportKeys::from_selected_imports(selected_register_imports, selected_block_memory_imports, selected_control_imports);
    let selected_import_dominance = RuntimeGbaEffectGraphSelectedImportDominance::from_selected_imports(selected_block_memory_imports);
    let raw_output_selections = selected_raw_outputs_from_raw_outputs(
        &raw_outputs,
        selected_register_imports,
        selected_block_memory_imports,
        selected_control_imports,
        &selected_import_keys,
        &selected_import_dominance,
    );
    if raw_output_selections.len() >= PARALLEL_PREPARED_ENTRY_IMPORT_FIRST_EMISSION_MIN_RAW_OUTPUT_COUNT {
        return filtered_batches_from_raw_output_selections_parallel(
            &raw_output_selections,
            selected_register_imports,
            selected_block_memory_imports,
            selected_control_imports,
        );
    }

    filtered_batches_from_raw_output_selections_serial(
        raw_output_selections,
        selected_register_imports,
        selected_block_memory_imports,
        selected_control_imports,
    )
}

fn filtered_batches_from_raw_output_selections_serial(
    raw_output_selections: Box<[RuntimeGbaEffectGraphPreparedImportRawOutputSelection]>,
    selected_register_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
    selected_block_memory_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    selected_control_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
) -> Box<[RuntimeGbaEffectGraphPreparedEntryImportBatch]> {
    let mut emitted_register_imports = vec![false; selected_register_imports.len()];
    let mut emitted_block_memory_imports = vec![false; selected_block_memory_imports.len()];
    let mut emitted_control_imports = vec![false; selected_control_imports.len()];
    let mut batches = Vec::with_capacity(raw_output_selections.len());

    for output_selection in raw_output_selections {
        let mut static_prepared_register_entry_imports = None;
        let raw_register_entry_import_capacity = output_selection.selected_register_entry_import_indices.len();
        for selected_index in output_selection
            .selected_register_entry_import_indices
            .into_vec()
        {
            if emitted_register_imports[selected_index] {
                continue;
            }
            emitted_register_imports[selected_index] = true;
            static_prepared_register_entry_imports
                .get_or_insert_with(|| Vec::with_capacity(initial_prepared_import_capacity(raw_register_entry_import_capacity)))
                .push(selected_register_imports[selected_index]);
        }

        let mut static_prepared_block_memory_entry_imports = None;
        let raw_block_memory_entry_import_capacity = output_selection
            .selected_block_memory_entry_import_indices
            .len();
        for selected_index in output_selection
            .selected_block_memory_entry_import_indices
            .into_vec()
        {
            if emitted_block_memory_imports[selected_index] {
                continue;
            }
            emitted_block_memory_imports[selected_index] = true;
            static_prepared_block_memory_entry_imports
                .get_or_insert_with(|| Vec::with_capacity(initial_prepared_import_capacity(raw_block_memory_entry_import_capacity)))
                .push(selected_block_memory_imports[selected_index]);
        }

        let mut static_prepared_control_entry_imports = None;
        let raw_control_entry_import_capacity = output_selection.selected_control_entry_import_indices.len();
        for selected_index in output_selection
            .selected_control_entry_import_indices
            .into_vec()
        {
            if emitted_control_imports[selected_index] {
                continue;
            }
            emitted_control_imports[selected_index] = true;
            static_prepared_control_entry_imports
                .get_or_insert_with(|| Vec::with_capacity(initial_prepared_import_capacity(raw_control_entry_import_capacity)))
                .push(selected_control_imports[selected_index]);
        }

        let batch = RuntimeGbaEffectGraphPreparedEntryImportBatch {
            static_prepared_register_entry_imports: static_prepared_register_entry_imports
                .unwrap_or_default()
                .into_boxed_slice(),
            static_prepared_block_memory_entry_imports: static_prepared_block_memory_entry_imports
                .unwrap_or_default()
                .into_boxed_slice(),
            static_prepared_control_entry_imports: static_prepared_control_entry_imports
                .unwrap_or_default()
                .into_boxed_slice(),
        };
        if !batch.is_empty() {
            batches.push(batch);
        }
    }

    batches.into_boxed_slice()
}

fn filtered_batches_from_raw_output_selections_parallel(
    raw_output_selections: &[RuntimeGbaEffectGraphPreparedImportRawOutputSelection],
    selected_register_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
    selected_block_memory_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    selected_control_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
) -> Box<[RuntimeGbaEffectGraphPreparedEntryImportBatch]> {
    let first_register_raw_output_indices = atomic_usize_vec(selected_register_imports.len(), UNSEEN_PREPARED_ENTRY_IMPORT_RAW_OUTPUT_INDEX);
    let first_block_memory_raw_output_indices = atomic_usize_vec(selected_block_memory_imports.len(), UNSEEN_PREPARED_ENTRY_IMPORT_RAW_OUTPUT_INDEX);
    let first_control_raw_output_indices = atomic_usize_vec(selected_control_imports.len(), UNSEEN_PREPARED_ENTRY_IMPORT_RAW_OUTPUT_INDEX);

    raw_output_selections.par_iter().for_each(|output_selection| {
        for selected_index in &output_selection.selected_register_entry_import_indices {
            first_register_raw_output_indices[*selected_index].fetch_min(output_selection.raw_output_index, Ordering::Relaxed);
        }
        for selected_index in &output_selection.selected_block_memory_entry_import_indices {
            first_block_memory_raw_output_indices[*selected_index].fetch_min(output_selection.raw_output_index, Ordering::Relaxed);
        }
        for selected_index in &output_selection.selected_control_entry_import_indices {
            first_control_raw_output_indices[*selected_index].fetch_min(output_selection.raw_output_index, Ordering::Relaxed);
        }
    });

    let batch_outputs = raw_output_selections
        .par_iter()
        .map(|output_selection| {
            prepared_entry_import_batch_from_first_raw_output_selection(
                output_selection,
                selected_register_imports,
                selected_block_memory_imports,
                selected_control_imports,
                &first_register_raw_output_indices,
                &first_block_memory_raw_output_indices,
                &first_control_raw_output_indices,
            )
        })
        .collect::<Vec<_>>()
        .into_boxed_slice();
    ordered_survivor_outputs_from_optional_outputs(batch_outputs)
}

fn prepared_entry_import_batch_from_first_raw_output_selection(
    output_selection: &RuntimeGbaEffectGraphPreparedImportRawOutputSelection,
    selected_register_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
    selected_block_memory_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    selected_control_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    first_register_raw_output_indices: &[AtomicUsize],
    first_block_memory_raw_output_indices: &[AtomicUsize],
    first_control_raw_output_indices: &[AtomicUsize],
) -> Option<RuntimeGbaEffectGraphPreparedEntryImportBatch> {
    let mut static_prepared_register_entry_imports = None;
    let mut previous_emitted_register_index = None;
    for selected_index in &output_selection.selected_register_entry_import_indices {
        if previous_emitted_register_index == Some(*selected_index) {
            continue;
        }
        if first_register_raw_output_indices[*selected_index].load(Ordering::Relaxed) != output_selection.raw_output_index {
            continue;
        }
        previous_emitted_register_index = Some(*selected_index);
        static_prepared_register_entry_imports
            .get_or_insert_with(|| Vec::with_capacity(initial_prepared_import_capacity(output_selection.selected_register_entry_import_indices.len())))
            .push(selected_register_imports[*selected_index]);
    }

    let mut static_prepared_block_memory_entry_imports = None;
    let mut previous_emitted_block_memory_index = None;
    for selected_index in &output_selection.selected_block_memory_entry_import_indices {
        if previous_emitted_block_memory_index == Some(*selected_index) {
            continue;
        }
        if first_block_memory_raw_output_indices[*selected_index].load(Ordering::Relaxed) != output_selection.raw_output_index {
            continue;
        }
        previous_emitted_block_memory_index = Some(*selected_index);
        static_prepared_block_memory_entry_imports
            .get_or_insert_with(|| {
                Vec::with_capacity(initial_prepared_import_capacity(
                    output_selection
                        .selected_block_memory_entry_import_indices
                        .len(),
                ))
            })
            .push(selected_block_memory_imports[*selected_index]);
    }

    let mut static_prepared_control_entry_imports = None;
    let mut previous_emitted_control_index = None;
    for selected_index in &output_selection.selected_control_entry_import_indices {
        if previous_emitted_control_index == Some(*selected_index) {
            continue;
        }
        if first_control_raw_output_indices[*selected_index].load(Ordering::Relaxed) != output_selection.raw_output_index {
            continue;
        }
        previous_emitted_control_index = Some(*selected_index);
        static_prepared_control_entry_imports
            .get_or_insert_with(|| Vec::with_capacity(initial_prepared_import_capacity(output_selection.selected_control_entry_import_indices.len())))
            .push(selected_control_imports[*selected_index]);
    }

    let batch = RuntimeGbaEffectGraphPreparedEntryImportBatch {
        static_prepared_register_entry_imports: static_prepared_register_entry_imports
            .unwrap_or_default()
            .into_boxed_slice(),
        static_prepared_block_memory_entry_imports: static_prepared_block_memory_entry_imports
            .unwrap_or_default()
            .into_boxed_slice(),
        static_prepared_control_entry_imports: static_prepared_control_entry_imports
            .unwrap_or_default()
            .into_boxed_slice(),
    };
    (!batch.is_empty()).then_some(batch)
}

fn atomic_usize_vec(
    len: usize,
    value: usize,
) -> Vec<AtomicUsize> {
    (0..len).map(|_| AtomicUsize::new(value)).collect()
}

fn selected_raw_outputs_from_raw_outputs(
    raw_outputs: &[RuntimeGbaEffectGraphPreparedImportOutput],
    selected_register_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
    selected_block_memory_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    selected_control_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    selected_import_keys: &RuntimeGbaEffectGraphSelectedImportKeys,
    selected_import_dominance: &RuntimeGbaEffectGraphSelectedImportDominance,
) -> Box<[RuntimeGbaEffectGraphPreparedImportRawOutputSelection]> {
    if raw_outputs.len() >= PARALLEL_PREPARED_ENTRY_IMPORT_FILTER_MIN_RAW_OUTPUT_COUNT {
        let output_selections = raw_outputs
            .par_iter()
            .enumerate()
            .map(|(raw_output_index, output)| {
                let output_selection = selected_raw_output_from_raw_output(
                    raw_output_index,
                    output,
                    selected_register_imports,
                    selected_block_memory_imports,
                    selected_control_imports,
                    selected_import_keys.register_entry_import_keys(),
                    selected_import_keys.block_memory_entry_import_keys(),
                    selected_import_keys.control_entry_import_keys(),
                    selected_import_dominance,
                );
                (!output_selection.is_empty()).then_some(output_selection)
            })
            .collect::<Vec<_>>()
            .into_boxed_slice();
        return ordered_survivor_outputs_from_optional_outputs(output_selections);
    }

    raw_outputs
        .iter()
        .enumerate()
        .filter_map(|(raw_output_index, output)| {
            let output_selection = selected_raw_output_from_raw_output(
                raw_output_index,
                output,
                selected_register_imports,
                selected_block_memory_imports,
                selected_control_imports,
                selected_import_keys.register_entry_import_keys(),
                selected_import_keys.block_memory_entry_import_keys(),
                selected_import_keys.control_entry_import_keys(),
                selected_import_dominance,
            );
            (!output_selection.is_empty()).then_some(output_selection)
        })
        .collect::<Vec<_>>()
        .into_boxed_slice()
}

fn selected_raw_output_from_raw_output(
    raw_output_index: usize,
    output: &RuntimeGbaEffectGraphPreparedImportOutput,
    selected_register_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
    selected_block_memory_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    selected_control_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    selected_register_import_keys: &[PreparedRegisterEntryImportKey],
    selected_block_memory_import_keys: &[PreparedBlockMemoryEntryImportKey],
    selected_control_import_keys: &[PreparedControlEntryImportKey],
    selected_import_dominance: &RuntimeGbaEffectGraphSelectedImportDominance,
) -> RuntimeGbaEffectGraphPreparedImportRawOutputSelection {
    let mut selected_register_entry_import_indices = None;
    let mut selected_register_search_start = 0usize;
    let mut previous_register_entry_import_key = None;
    for entry_import in output.static_prepared_register_entry_imports.iter().copied() {
        if selected_import_dominance
            .block_memory_entry_index_for_register_import(entry_import)
            .is_some()
        {
            continue;
        }
        if let Some(selected_index) = selected_register_entry_import_index_from_cursor(
            selected_register_import_keys,
            entry_import,
            &mut selected_register_search_start,
            &mut previous_register_entry_import_key,
        ) {
            if selected_register_imports[selected_index] != entry_import {
                continue;
            }
            selected_register_entry_import_indices
                .get_or_insert_with(|| Vec::with_capacity(initial_prepared_import_capacity(output.static_prepared_register_entry_imports.len())))
                .push(selected_index);
        }
    }

    let mut selected_block_memory_entry_import_indices = None;
    let mut selected_block_memory_search_start = 0usize;
    let mut previous_block_memory_entry_import_key = None;
    for entry_import in output
        .static_prepared_block_memory_entry_imports
        .iter()
        .copied()
    {
        if let Some(selected_index) = selected_block_memory_entry_import_index_from_cursor(
            selected_block_memory_import_keys,
            entry_import,
            &mut selected_block_memory_search_start,
            &mut previous_block_memory_entry_import_key,
        ) {
            if selected_block_memory_imports[selected_index] != entry_import {
                continue;
            }
            selected_block_memory_entry_import_indices
                .get_or_insert_with(|| Vec::with_capacity(initial_prepared_import_capacity(output.static_prepared_block_memory_entry_imports.len())))
                .push(selected_index);
        }
    }

    let mut selected_control_entry_import_indices = None;
    let mut selected_control_search_start = 0usize;
    let mut previous_control_entry_import_key = None;
    for entry_import in output.static_prepared_control_entry_imports.iter().copied() {
        if let Some(selected_index) = selected_control_entry_import_index_from_cursor(
            selected_control_import_keys,
            entry_import,
            &mut selected_control_search_start,
            &mut previous_control_entry_import_key,
        ) {
            if selected_control_imports[selected_index] != entry_import {
                continue;
            }
            selected_control_entry_import_indices
                .get_or_insert_with(|| Vec::with_capacity(initial_prepared_import_capacity(output.static_prepared_control_entry_imports.len())))
                .push(selected_index);
        }
    }

    RuntimeGbaEffectGraphPreparedImportRawOutputSelection {
        raw_output_index,
        selected_register_entry_import_indices: selected_register_entry_import_indices
            .unwrap_or_default()
            .into_boxed_slice(),
        selected_block_memory_entry_import_indices: selected_block_memory_entry_import_indices
            .unwrap_or_default()
            .into_boxed_slice(),
        selected_control_entry_import_indices: selected_control_entry_import_indices
            .unwrap_or_default()
            .into_boxed_slice(),
    }
}

fn selected_register_entry_import_index_from_cursor(
    selected_register_import_keys: &[PreparedRegisterEntryImportKey],
    entry_import: GbaMachineArm7tdmiPreparedRegisterEntryImport,
    search_start: &mut usize,
    previous_entry_import_key: &mut Option<PreparedRegisterEntryImportKey>,
) -> Option<usize> {
    let entry_import_key = prepared_register_entry_import_key(entry_import);
    if previous_entry_import_key.is_some_and(|previous_entry_import_key| entry_import_key < previous_entry_import_key) {
        *search_start = 0;
    }
    *previous_entry_import_key = Some(entry_import_key);

    let Some(selected_import_key) = selected_register_import_keys.get(*search_start) else {
        return None;
    };
    if *selected_import_key == entry_import_key {
        return Some(*search_start);
    }
    if *selected_import_key > entry_import_key {
        return None;
    }

    let selected_import_keys = selected_register_import_keys.get(search_start.saturating_add(1)..)?;
    let selected_index = selected_import_keys
        .partition_point(|selected_import_key| *selected_import_key < entry_import_key)
        .saturating_add(search_start.saturating_add(1));
    *search_start = selected_index;
    selected_register_import_keys
        .get(selected_index)
        .is_some_and(|selected_import_key| *selected_import_key == entry_import_key)
        .then_some(selected_index)
}

fn selected_block_memory_entry_import_index_from_cursor(
    selected_block_memory_import_keys: &[PreparedBlockMemoryEntryImportKey],
    entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
    search_start: &mut usize,
    previous_entry_import_key: &mut Option<PreparedBlockMemoryEntryImportKey>,
) -> Option<usize> {
    let entry_import_key = prepared_block_memory_entry_import_key(entry_import);
    if previous_entry_import_key.is_some_and(|previous_entry_import_key| entry_import_key < previous_entry_import_key) {
        *search_start = 0;
    }
    *previous_entry_import_key = Some(entry_import_key);

    let Some(selected_import_key) = selected_block_memory_import_keys.get(*search_start) else {
        return None;
    };
    if *selected_import_key == entry_import_key {
        return Some(*search_start);
    }
    if *selected_import_key > entry_import_key {
        return None;
    }

    let selected_import_keys = selected_block_memory_import_keys.get(search_start.saturating_add(1)..)?;
    let selected_index = selected_import_keys
        .partition_point(|selected_import_key| *selected_import_key < entry_import_key)
        .saturating_add(search_start.saturating_add(1));
    *search_start = selected_index;
    selected_block_memory_import_keys
        .get(selected_index)
        .is_some_and(|selected_import_key| *selected_import_key == entry_import_key)
        .then_some(selected_index)
}

fn selected_control_entry_import_index_from_cursor(
    selected_control_import_keys: &[PreparedControlEntryImportKey],
    entry_import: GbaMachineArm7tdmiPreparedControlEntryImport,
    search_start: &mut usize,
    previous_entry_import_key: &mut Option<PreparedControlEntryImportKey>,
) -> Option<usize> {
    let entry_import_key = prepared_control_entry_import_key(entry_import);
    if previous_entry_import_key.is_some_and(|previous_entry_import_key| entry_import_key < previous_entry_import_key) {
        *search_start = 0;
    }
    *previous_entry_import_key = Some(entry_import_key);

    let Some(selected_import_key) = selected_control_import_keys.get(*search_start) else {
        return None;
    };
    if *selected_import_key == entry_import_key {
        return Some(*search_start);
    }
    if *selected_import_key > entry_import_key {
        return None;
    }

    let selected_import_keys = selected_control_import_keys.get(search_start.saturating_add(1)..)?;
    let selected_index = selected_import_keys
        .partition_point(|selected_import_key| *selected_import_key < entry_import_key)
        .saturating_add(search_start.saturating_add(1));
    *search_start = selected_index;
    selected_control_import_keys
        .get(selected_index)
        .is_some_and(|selected_import_key| *selected_import_key == entry_import_key)
        .then_some(selected_index)
}

fn prepared_register_entry_import_key(entry_import: GbaMachineArm7tdmiPreparedRegisterEntryImport) -> PreparedRegisterEntryImportKey {
    prepared_register_entry_address_key(entry_import)
}

fn prepared_block_memory_entry_import_key(entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport) -> PreparedBlockMemoryEntryImportKey {
    (
        entry_import.instruction_address(),
        execution_mode_rank(entry_import.execution_mode()),
        prepared_memory_entry_kind_rank(entry_import.kind()),
    )
}

fn prepared_register_entry_address_key(entry_import: GbaMachineArm7tdmiPreparedRegisterEntryImport) -> PreparedEntryAddressKey {
    (entry_import.instruction_address(), execution_mode_rank(entry_import.execution_mode()))
}

fn prepared_block_memory_entry_address_key(entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport) -> PreparedEntryAddressKey {
    (entry_import.instruction_address(), execution_mode_rank(entry_import.execution_mode()))
}

fn prepared_control_entry_import_key(entry_import: GbaMachineArm7tdmiPreparedControlEntryImport) -> PreparedControlEntryImportKey {
    (
        entry_import.instruction_address(),
        execution_mode_rank(entry_import.execution_mode()),
        prepared_control_entry_kind_rank(entry_import.kind()),
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct RuntimeGbaEffectGraphPreparedPackageImportDescriptor {
    candidate: RuntimeGbaEffectGraphPreparedPackageCandidate,
    register_start_index: usize,
    register_count: usize,
    block_memory_start_index: usize,
    block_memory_count: usize,
    control_start_index: usize,
    control_count: usize,
}

impl RuntimeGbaEffectGraphPreparedPackageImportDescriptor {
    fn from_import_slices(
        static_prepared_register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
        static_prepared_block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
        static_prepared_control_entry_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
    ) -> Option<Self> {
        let candidate = RuntimeGbaEffectGraphPreparedPackageCandidate::from_import_slices(
            static_prepared_register_entry_imports,
            static_prepared_block_memory_entry_imports,
            static_prepared_control_entry_imports,
        )?;
        Some(Self {
            candidate,
            register_start_index: 0,
            register_count: static_prepared_register_entry_imports.len(),
            block_memory_start_index: 0,
            block_memory_count: static_prepared_block_memory_entry_imports.len(),
            control_start_index: 0,
            control_count: static_prepared_control_entry_imports.len(),
        })
    }

    const fn candidate(self) -> RuntimeGbaEffectGraphPreparedPackageCandidate {
        self.candidate
    }

    const fn with_offsets(
        self,
        register_offset: usize,
        block_memory_offset: usize,
        control_offset: usize,
    ) -> Self {
        Self {
            register_start_index: self.register_start_index.saturating_add(register_offset),
            block_memory_start_index: self
                .block_memory_start_index
                .saturating_add(block_memory_offset),
            control_start_index: self.control_start_index.saturating_add(control_offset),
            ..self
        }
    }

    fn batch_from_output(
        self,
        output: &RuntimeGbaEffectGraphPreparedImportOutput,
    ) -> RuntimeGbaEffectGraphPreparedEntryImportBatch {
        RuntimeGbaEffectGraphPreparedEntryImportBatch {
            static_prepared_register_entry_imports: output.static_prepared_register_entry_imports
                [self.register_start_index..self.register_start_index.saturating_add(self.register_count)]
                .into(),
            static_prepared_block_memory_entry_imports: output.static_prepared_block_memory_entry_imports[self.block_memory_start_index
                ..self
                    .block_memory_start_index
                    .saturating_add(self.block_memory_count)]
                .into(),
            static_prepared_control_entry_imports: output.static_prepared_control_entry_imports
                [self.control_start_index..self.control_start_index.saturating_add(self.control_count)]
                .into(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct RuntimeGbaEffectGraphPreparedImportOutput {
    static_prepared_register_entry_imports: Box<[GbaMachineArm7tdmiPreparedRegisterEntryImport]>,
    static_prepared_block_memory_entry_imports: Box<[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport]>,
    static_prepared_control_entry_imports: Box<[GbaMachineArm7tdmiPreparedControlEntryImport]>,
    package_candidates: Box<[RuntimeGbaEffectGraphPreparedPackageCandidate]>,
    package_descriptors: Box<[RuntimeGbaEffectGraphPreparedPackageImportDescriptor]>,
}

impl RuntimeGbaEffectGraphPreparedImportOutput {
    #[cfg(test)]
    pub(super) fn from_import_vectors(
        static_prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
        static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
    ) -> Self {
        Self::from_import_vectors_with_control(static_prepared_register_entry_imports, static_prepared_block_memory_entry_imports, Vec::new())
    }

    #[cfg(test)]
    pub(super) fn from_import_vectors_with_control(
        static_prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
        static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
        static_prepared_control_entry_imports: Vec<GbaMachineArm7tdmiPreparedControlEntryImport>,
    ) -> Self {
        Self::from_import_vectors_with_control_and_package_stats(
            static_prepared_register_entry_imports,
            static_prepared_block_memory_entry_imports,
            static_prepared_control_entry_imports,
            Vec::new(),
            Vec::new(),
        )
    }

    #[cfg(test)]
    fn from_test_package_import_vectors_with_control(
        static_prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
        static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
        static_prepared_control_entry_imports: Vec<GbaMachineArm7tdmiPreparedControlEntryImport>,
    ) -> Self {
        let package_descriptors = package_descriptor_vector_from_import_slices(
            &static_prepared_register_entry_imports,
            &static_prepared_block_memory_entry_imports,
            &static_prepared_control_entry_imports,
        );
        let package_candidates = package_candidates_from_package_descriptors(&package_descriptors);
        Self::from_import_vectors_with_control_and_package_stats(
            static_prepared_register_entry_imports,
            static_prepared_block_memory_entry_imports,
            static_prepared_control_entry_imports,
            package_candidates,
            package_descriptors,
        )
    }

    fn from_import_vectors_with_control_and_package_stats(
        static_prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
        static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
        static_prepared_control_entry_imports: Vec<GbaMachineArm7tdmiPreparedControlEntryImport>,
        package_candidates: Vec<RuntimeGbaEffectGraphPreparedPackageCandidate>,
        package_descriptors: Vec<RuntimeGbaEffectGraphPreparedPackageImportDescriptor>,
    ) -> Self {
        Self {
            static_prepared_register_entry_imports: static_prepared_register_entry_imports.into_boxed_slice(),
            static_prepared_block_memory_entry_imports: static_prepared_block_memory_entry_imports.into_boxed_slice(),
            static_prepared_control_entry_imports: static_prepared_control_entry_imports.into_boxed_slice(),
            package_candidates: package_candidates.into_boxed_slice(),
            package_descriptors: package_descriptors.into_boxed_slice(),
        }
    }

    #[cfg(test)]
    pub(super) fn from_block_memory_entry_imports(static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>) -> Self {
        Self::from_import_vectors(Vec::new(), static_prepared_block_memory_entry_imports)
    }

    pub(super) fn from_self_contained_block_memory_entry_imports(
        static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>
    ) -> Self {
        let package_descriptors = package_descriptors_from_self_contained_block_memory_entry_imports(&static_prepared_block_memory_entry_imports);
        let package_candidates = package_candidates_from_package_descriptors(&package_descriptors);
        Self::from_import_vectors_with_control_and_package_stats(
            Vec::new(),
            static_prepared_block_memory_entry_imports,
            Vec::new(),
            package_candidates,
            package_descriptors,
        )
    }

    pub(super) fn from_self_contained_block_memory_entry_imports_if_non_empty(
        static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>
    ) -> Option<Self> {
        if static_prepared_block_memory_entry_imports.is_empty() {
            return None;
        }

        Some(Self::from_self_contained_block_memory_entry_imports(static_prepared_block_memory_entry_imports))
    }

    fn into_import_slices(
        self
    ) -> (
        Box<[GbaMachineArm7tdmiPreparedRegisterEntryImport]>,
        Box<[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport]>,
        Box<[GbaMachineArm7tdmiPreparedControlEntryImport]>,
    ) {
        (
            self.static_prepared_register_entry_imports,
            self.static_prepared_block_memory_entry_imports,
            self.static_prepared_control_entry_imports,
        )
    }

    pub(super) fn static_prepared_register_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedRegisterEntryImport] {
        &self.static_prepared_register_entry_imports
    }

    pub(super) fn static_prepared_block_memory_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport] {
        &self.static_prepared_block_memory_entry_imports
    }

    pub(super) fn static_prepared_control_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedControlEntryImport] {
        &self.static_prepared_control_entry_imports
    }

    pub(super) fn register_entry_import_count(&self) -> usize {
        self.static_prepared_register_entry_imports.len()
    }

    pub(super) fn block_memory_entry_import_count(&self) -> usize {
        self.static_prepared_block_memory_entry_imports.len()
    }

    pub(super) fn control_entry_import_count(&self) -> usize {
        self.static_prepared_control_entry_imports.len()
    }

    pub(super) fn package_candidates(&self) -> &[RuntimeGbaEffectGraphPreparedPackageCandidate] {
        &self.package_candidates
    }

    fn package_descriptors(&self) -> &[RuntimeGbaEffectGraphPreparedPackageImportDescriptor] {
        &self.package_descriptors
    }

    #[cfg(test)]
    pub(super) fn has_block_memory_entry_imports(&self) -> bool {
        !self.static_prepared_block_memory_entry_imports.is_empty()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.static_prepared_register_entry_imports.is_empty()
            && self.static_prepared_block_memory_entry_imports.is_empty()
            && self.static_prepared_control_entry_imports.is_empty()
    }
}

#[derive(Debug, Default)]
struct RuntimeGbaEffectGraphPreparedImportOutputBuilder {
    static_prepared_register_entry_imports: Option<Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>>,
    register_entry_import_capacity_hint: usize,
    static_prepared_block_memory_entry_imports: Option<Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>>,
    block_memory_entry_import_capacity_hint: usize,
    static_prepared_control_entry_imports: Option<Vec<GbaMachineArm7tdmiPreparedControlEntryImport>>,
    control_entry_import_capacity_hint: usize,
    package_candidates: Vec<RuntimeGbaEffectGraphPreparedPackageCandidate>,
    package_descriptors: Vec<RuntimeGbaEffectGraphPreparedPackageImportDescriptor>,
}

const PREPARED_IMPORT_INITIAL_CAPACITY_LIMIT: usize = 16;

impl RuntimeGbaEffectGraphPreparedImportOutputBuilder {
    fn with_capacity(
        register_entry_import_capacity: usize,
        block_memory_entry_import_capacity: usize,
    ) -> Self {
        Self {
            static_prepared_register_entry_imports: None,
            register_entry_import_capacity_hint: register_entry_import_capacity,
            static_prepared_block_memory_entry_imports: None,
            block_memory_entry_import_capacity_hint: block_memory_entry_import_capacity,
            static_prepared_control_entry_imports: None,
            control_entry_import_capacity_hint: register_entry_import_capacity,
            package_candidates: Vec::new(),
            package_descriptors: Vec::new(),
        }
    }

    fn extend_package_output(
        &mut self,
        output: RuntimeGbaEffectGraphPreparedImportOutput,
    ) {
        let register_offset = self
            .static_prepared_register_entry_imports
            .as_ref()
            .map_or(0, Vec::len);
        let block_memory_offset = self
            .static_prepared_block_memory_entry_imports
            .as_ref()
            .map_or(0, Vec::len);
        let control_offset = self
            .static_prepared_control_entry_imports
            .as_ref()
            .map_or(0, Vec::len);
        self.package_descriptors.extend(
            output
                .package_descriptors
                .iter()
                .copied()
                .map(|package_descriptor| package_descriptor.with_offsets(register_offset, block_memory_offset, control_offset)),
        );
        self.package_candidates
            .extend(output.package_candidates.iter().copied());
        for entry_import in output.static_prepared_register_entry_imports {
            self.push_register_entry_import(entry_import);
        }
        for entry_import in output.static_prepared_block_memory_entry_imports {
            self.push_block_memory_entry_import(entry_import);
        }
        for entry_import in output.static_prepared_control_entry_imports {
            self.push_control_entry_import(entry_import);
        }
    }

    pub(super) fn push_register_entry_import(
        &mut self,
        entry_import: GbaMachineArm7tdmiPreparedRegisterEntryImport,
    ) {
        self.static_prepared_register_entry_imports
            .get_or_insert_with(|| Vec::with_capacity(initial_prepared_import_capacity(self.register_entry_import_capacity_hint)))
            .push(entry_import);
    }

    pub(super) fn push_block_memory_entry_import(
        &mut self,
        entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
    ) {
        self.static_prepared_block_memory_entry_imports
            .get_or_insert_with(|| Vec::with_capacity(initial_prepared_import_capacity(self.block_memory_entry_import_capacity_hint)))
            .push(entry_import);
    }

    pub(super) fn push_control_entry_import(
        &mut self,
        entry_import: GbaMachineArm7tdmiPreparedControlEntryImport,
    ) {
        self.static_prepared_control_entry_imports
            .get_or_insert_with(|| Vec::with_capacity(initial_prepared_import_capacity(self.control_entry_import_capacity_hint)))
            .push(entry_import);
    }

    fn finish_if_non_empty(self) -> Option<RuntimeGbaEffectGraphPreparedImportOutput> {
        let Self {
            static_prepared_register_entry_imports,
            static_prepared_block_memory_entry_imports,
            static_prepared_control_entry_imports,
            package_candidates,
            package_descriptors,
            ..
        } = self;
        let static_prepared_register_entry_imports = static_prepared_register_entry_imports.unwrap_or_default();
        let static_prepared_block_memory_entry_imports = static_prepared_block_memory_entry_imports.unwrap_or_default();
        let static_prepared_control_entry_imports = static_prepared_control_entry_imports.unwrap_or_default();
        if static_prepared_register_entry_imports.is_empty()
            && static_prepared_block_memory_entry_imports.is_empty()
            && static_prepared_control_entry_imports.is_empty()
        {
            return None;
        }

        Some(RuntimeGbaEffectGraphPreparedImportOutput::from_import_vectors_with_control_and_package_stats(
            static_prepared_register_entry_imports,
            static_prepared_block_memory_entry_imports,
            static_prepared_control_entry_imports,
            package_candidates,
            package_descriptors,
        ))
    }

    fn finish_as_single_package_if_non_empty(self) -> Option<RuntimeGbaEffectGraphPreparedImportOutput> {
        let static_prepared_register_entry_imports = self
            .static_prepared_register_entry_imports
            .as_deref()
            .unwrap_or_default();
        let static_prepared_block_memory_entry_imports = self
            .static_prepared_block_memory_entry_imports
            .as_deref()
            .unwrap_or_default();
        let static_prepared_control_entry_imports = self
            .static_prepared_control_entry_imports
            .as_deref()
            .unwrap_or_default();
        let package_descriptors = package_descriptor_vector_from_import_slices(
            static_prepared_register_entry_imports,
            static_prepared_block_memory_entry_imports,
            static_prepared_control_entry_imports,
        );
        let package_candidates = package_candidates_from_package_descriptors(&package_descriptors);
        let mut output_builder = self;
        output_builder.package_candidates = package_candidates;
        output_builder.package_descriptors = package_descriptors;
        output_builder.finish_if_non_empty()
    }
}

fn package_descriptor_vector_from_import_slices(
    static_prepared_register_entry_imports: &[GbaMachineArm7tdmiPreparedRegisterEntryImport],
    static_prepared_block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport],
    static_prepared_control_entry_imports: &[GbaMachineArm7tdmiPreparedControlEntryImport],
) -> Vec<RuntimeGbaEffectGraphPreparedPackageImportDescriptor> {
    RuntimeGbaEffectGraphPreparedPackageImportDescriptor::from_import_slices(
        static_prepared_register_entry_imports,
        static_prepared_block_memory_entry_imports,
        static_prepared_control_entry_imports,
    )
    .into_iter()
    .collect()
}

fn package_descriptors_from_self_contained_block_memory_entry_imports(
    static_prepared_block_memory_entry_imports: &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport]
) -> Vec<RuntimeGbaEffectGraphPreparedPackageImportDescriptor> {
    static_prepared_block_memory_entry_imports
        .iter()
        .enumerate()
        .filter_map(|(block_memory_index, entry_import)| {
            RuntimeGbaEffectGraphPreparedPackageImportDescriptor::from_import_slices(&[], std::slice::from_ref(entry_import), &[])
                .map(|package_descriptor| package_descriptor.with_offsets(0, block_memory_index, 0))
        })
        .collect()
}

fn package_candidates_from_package_descriptors(
    package_descriptors: &[RuntimeGbaEffectGraphPreparedPackageImportDescriptor]
) -> Vec<RuntimeGbaEffectGraphPreparedPackageCandidate> {
    package_descriptors
        .iter()
        .copied()
        .map(RuntimeGbaEffectGraphPreparedPackageImportDescriptor::candidate)
        .collect()
}

const fn initial_prepared_import_capacity(capacity_hint: usize) -> usize {
    if capacity_hint < PREPARED_IMPORT_INITIAL_CAPACITY_LIMIT {
        capacity_hint
    } else {
        PREPARED_IMPORT_INITIAL_CAPACITY_LIMIT
    }
}

fn prepared_entry_import_batch_contains_seed_address(
    batch: &RuntimeGbaEffectGraphPreparedEntryImportBatch,
    arm_seed_addresses: &[u64],
    thumb_seed_addresses: &[u64],
) -> bool {
    batch
        .static_prepared_register_entry_imports()
        .iter()
        .copied()
        .any(|entry_import| {
            prepared_entry_import_contains_seed_address_and_exit_contract(
                entry_import.instruction_address(),
                entry_import.execution_mode(),
                entry_import.op_count(),
                entry_import.exit_contract(),
                arm_seed_addresses,
                thumb_seed_addresses,
            )
        })
        || batch
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .any(|entry_import| {
                prepared_entry_import_contains_seed_address_and_exit_contract(
                    entry_import.instruction_address(),
                    entry_import.execution_mode(),
                    entry_import.op_count(),
                    entry_import.exit_contract(),
                    arm_seed_addresses,
                    thumb_seed_addresses,
                )
            })
        || batch
            .static_prepared_control_entry_imports()
            .iter()
            .copied()
            .any(|entry_import| {
                prepared_entry_import_contains_seed_address_and_exit_contract(
                    entry_import.instruction_address(),
                    entry_import.execution_mode(),
                    entry_import.instruction_count(),
                    entry_import.exit_contract(),
                    arm_seed_addresses,
                    thumb_seed_addresses,
                )
            })
}

fn prepared_entry_import_contains_seed_address_and_exit_contract(
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    op_count: u16,
    exit_contract: EffectGraphPreparedExitContract,
    arm_seed_addresses: &[u64],
    thumb_seed_addresses: &[u64],
) -> bool {
    if prepared_entry_import_contains_seed_address(instruction_address, execution_mode, op_count, arm_seed_addresses, thumb_seed_addresses) {
        return true;
    }
    let terminal_instruction_address = exit_contract.terminal_instruction_address();
    if terminal_instruction_address == 0 {
        return false;
    }
    let seed_addresses = match execution_mode {
        emulation_arm_core::ArmExecutionMode::Arm => arm_seed_addresses,
        emulation_arm_core::ArmExecutionMode::Thumb => thumb_seed_addresses,
    };
    sorted_seed_addresses_contains_address(seed_addresses, terminal_instruction_address)
}

fn prepared_entry_import_contains_seed_address(
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    op_count: u16,
    arm_seed_addresses: &[u64],
    thumb_seed_addresses: &[u64],
) -> bool {
    if op_count == 0 {
        return false;
    }
    let seed_addresses = match execution_mode {
        emulation_arm_core::ArmExecutionMode::Arm => arm_seed_addresses,
        emulation_arm_core::ArmExecutionMode::Thumb => thumb_seed_addresses,
    };
    sorted_seed_addresses_intersect_instruction_range(
        seed_addresses,
        u64::from(instruction_address),
        u64::from(execution_mode.instruction_width_bytes()).saturating_mul(u64::from(op_count)),
    )
}

fn sorted_seed_addresses_intersect_instruction_range(
    seed_addresses: &[u64],
    start_address: u64,
    byte_count: u64,
) -> bool {
    if seed_addresses.is_empty() || byte_count == 0 {
        return false;
    }
    let end_address = start_address.saturating_add(byte_count);
    let first_candidate_index = seed_addresses.partition_point(|seed_address| *seed_address < start_address);
    seed_addresses
        .get(first_candidate_index)
        .is_some_and(|seed_address| *seed_address < end_address)
}

fn sorted_seed_addresses_contains_address(
    seed_addresses: &[u64],
    address: u64,
) -> bool {
    let candidate_index = seed_addresses.partition_point(|seed_address| *seed_address < address);
    seed_addresses
        .get(candidate_index)
        .is_some_and(|seed_address| *seed_address == address)
}

#[derive(Debug, Default)]
pub(in crate::runtime_gba_effect_graph_startup_analysis) struct RuntimeGbaEffectGraphPreparedImportScratch {
    static_prepared_register_entry_imports: ScratchVec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
    static_prepared_block_memory_entry_imports: ScratchVec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
    static_prepared_control_entry_imports: ScratchVec<GbaMachineArm7tdmiPreparedControlEntryImport>,
}

impl RuntimeGbaEffectGraphPreparedImportScratch {
    fn reset(
        &mut self,
        expected_register_count: usize,
        expected_block_memory_count: usize,
        expected_control_count: usize,
    ) {
        self.static_prepared_register_entry_imports
            .reset_with_min_capacity(expected_register_count);
        self.static_prepared_block_memory_entry_imports
            .reset_with_min_capacity(expected_block_memory_count);
        self.static_prepared_control_entry_imports
            .reset_with_min_capacity(expected_control_count);
    }

    fn append_copy(
        &mut self,
        output: &RuntimeGbaEffectGraphPreparedImportOutput,
    ) {
        self.static_prepared_register_entry_imports
            .extend_from_slice(output.static_prepared_register_entry_imports());
        self.static_prepared_block_memory_entry_imports
            .extend_from_slice(output.static_prepared_block_memory_entry_imports());
        self.static_prepared_control_entry_imports
            .extend_from_slice(output.static_prepared_control_entry_imports());
    }

    fn freeze_merged(&mut self) -> RuntimeGbaEffectGraphPreparedImportOutput {
        merge_static_prepared_register_entry_imports_in_scratch(&mut self.static_prepared_register_entry_imports);
        merge_static_prepared_block_memory_entry_imports_in_scratch(&mut self.static_prepared_block_memory_entry_imports);
        merge_static_prepared_control_entry_imports_in_scratch(&mut self.static_prepared_control_entry_imports);

        RuntimeGbaEffectGraphPreparedImportOutput {
            static_prepared_register_entry_imports: self.static_prepared_register_entry_imports.take_boxed_slice(),
            static_prepared_block_memory_entry_imports: self
                .static_prepared_block_memory_entry_imports
                .take_boxed_slice(),
            static_prepared_control_entry_imports: self.static_prepared_control_entry_imports.take_boxed_slice(),
            package_candidates: Box::default(),
            package_descriptors: Box::default(),
        }
    }
}

pub(in crate::runtime_gba_effect_graph_startup_analysis) fn static_prepared_entry_imports_from_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_report: &EffectGraphBuildReport,
    thumb_report: &EffectGraphBuildReport,
    build_scratch: &mut RuntimeGbaEffectGraphStartupBuildScratch,
) -> RuntimeGbaEffectGraphPreparedEntryImportBatches {
    let expected_register_count = arm_report
        .summary()
        .straight_line_optimizable_block_count()
        .saturating_add(thumb_report.summary().straight_line_optimizable_block_count());
    let expected_block_memory_count = arm_report
        .summary()
        .memory_effect_block_count()
        .saturating_add(thumb_report.summary().memory_effect_block_count());
    let raw_outputs = combine_prepared_import_outputs(
        collect_static_prepared_entry_imports_from_reports(rom_region, arm_report, thumb_report),
        collect_static_thumb_special_block_memory_entry_imports(rom_region, &mut build_scratch.ranges),
    );
    RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
        raw_outputs,
        expected_register_count,
        expected_block_memory_count,
        &mut build_scratch.imports,
    )
}

fn combine_prepared_import_outputs(
    first_outputs: RuntimeGbaEffectGraphPreparedImportRawOutputs,
    second_outputs: RuntimeGbaEffectGraphPreparedImportRawOutputs,
) -> RuntimeGbaEffectGraphPreparedImportRawOutputs {
    if first_outputs.is_empty() {
        return second_outputs;
    }
    if second_outputs.is_empty() {
        return first_outputs;
    }

    let mut raw_outputs = RuntimeGbaEffectGraphPreparedImportRawOutputs::with_capacity(
        first_outputs
            .outputs
            .len()
            .saturating_add(second_outputs.outputs.len()),
    );
    raw_outputs.extend_raw_outputs(first_outputs);
    raw_outputs.extend_raw_outputs(second_outputs);
    raw_outputs.finish()
}

pub(in crate::runtime_gba_effect_graph_startup_analysis) fn static_seeded_prepared_entry_imports_from_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_report: &EffectGraphBuildReport,
    thumb_report: &EffectGraphBuildReport,
    thumb_seed_block_start_addresses: &[u64],
    build_scratch: &mut RuntimeGbaEffectGraphStartupBuildScratch,
) -> RuntimeGbaEffectGraphPreparedEntryImportBatches {
    let expected_register_count = arm_report
        .summary()
        .straight_line_optimizable_block_count()
        .saturating_add(thumb_report.summary().straight_line_optimizable_block_count());
    let expected_block_memory_count = arm_report
        .summary()
        .memory_effect_block_count()
        .saturating_add(thumb_report.summary().memory_effect_block_count())
        .saturating_add(thumb_seed_block_start_addresses.len().saturating_mul(2));
    let raw_outputs = combine_prepared_import_outputs(
        collect_static_prepared_entry_imports_from_reports(rom_region, arm_report, thumb_report),
        collect_static_thumb_seeded_special_block_memory_entry_imports(rom_region, thumb_seed_block_start_addresses),
    );
    RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
        raw_outputs,
        expected_register_count,
        expected_block_memory_count,
        &mut build_scratch.imports,
    )
}

fn collect_static_prepared_entry_imports_from_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_report: &EffectGraphBuildReport,
    thumb_report: &EffectGraphBuildReport,
) -> RuntimeGbaEffectGraphPreparedImportRawOutputs {
    let (arm_imports, thumb_imports) = rayon::join(
        || collect_static_prepared_entry_import_batches_from_report(rom_region, arm_report, emulation_arm_core::ArmExecutionMode::Arm),
        || collect_static_prepared_entry_import_batches_from_report(rom_region, thumb_report, emulation_arm_core::ArmExecutionMode::Thumb),
    );
    combine_prepared_import_outputs(arm_imports, thumb_imports)
}

fn collect_static_prepared_entry_import_batches_from_report(
    rom_region: EffectGraphExecutableRegion<'_>,
    report: &EffectGraphBuildReport,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> RuntimeGbaEffectGraphPreparedImportRawOutputs {
    let blocks = report.blocks();
    let partitioning = gba_effect_graph_import_partitioning();
    if partitioning.should_run_parallel(blocks.len()) {
        let output_batches: Vec<_> = blocks
            .par_chunks(partitioning.target_items_per_partition())
            .map(|block_range| collect_static_prepared_entry_imports_from_blocks(rom_region, block_range, execution_mode))
            .collect();
        return RuntimeGbaEffectGraphPreparedImportRawOutputs::from_optional_outputs(output_batches.into_boxed_slice());
    }

    RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
        collect_static_prepared_entry_imports_from_blocks(rom_region, blocks, execution_mode)
            .into_iter()
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    )
}

fn collect_static_prepared_entry_imports_from_blocks(
    rom_region: EffectGraphExecutableRegion<'_>,
    blocks: &[EffectGraphBlock],
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<RuntimeGbaEffectGraphPreparedImportOutput> {
    let mut imports = RuntimeGbaEffectGraphPreparedImportOutputBuilder::with_capacity(blocks.len(), blocks.len());
    for (block_index, block) in blocks.iter().enumerate() {
        let next_block = blocks.get(block_index + 1);
        if let Some(package_output) = collect_static_prepared_entry_imports_from_block(rom_region, block, next_block, execution_mode) {
            imports.extend_package_output(package_output);
        }
    }
    imports.finish_if_non_empty()
}

fn collect_static_prepared_entry_imports_from_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    next_block: Option<&EffectGraphBlock>,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<RuntimeGbaEffectGraphPreparedImportOutput> {
    let mut imports = RuntimeGbaEffectGraphPreparedImportOutputBuilder::with_capacity(1, 1);
    if block.has_memory_effect() {
        if let Some(entry_import) = static_prepared_block_memory_entry_import_from_block(rom_region, block, execution_mode) {
            imports.push_block_memory_entry_import(entry_import);
        }
        if let Some(next_block) = next_block
            && let Some(entry_import) = static_prepared_direct_memory_entry_import_with_adjacent_register_suffix(rom_region, block, next_block, execution_mode)
        {
            imports.push_block_memory_entry_import(entry_import);
        }
        for_each_static_prepared_direct_memory_suffix_entry_import_from_dense_block(rom_region, block, execution_mode, |entry_import| {
            imports.push_block_memory_entry_import(entry_import)
        });
        if let Some(entry_import) = static_prepared_register_prefix_entry_import_from_memory_block(rom_region, block, execution_mode) {
            imports.push_register_entry_import(entry_import);
        }
        for_each_static_prepared_register_suffix_entry_import_from_memory_block(rom_region, block, execution_mode, |entry_import| {
            imports.push_register_entry_import(entry_import)
        });
    } else if let Some(entry_import) = static_prepared_register_entry_import_from_block(rom_region, block, execution_mode) {
        imports.push_register_entry_import(entry_import);
        for_each_static_prepared_register_suffix_entry_import_from_non_optimizable_register_block(rom_region, block, execution_mode, |entry_import| {
            imports.push_register_entry_import(entry_import)
        });
    } else if let Some(entry_import) = static_prepared_control_entry_import_from_branch_only_block(rom_region, block, execution_mode) {
        imports.push_control_entry_import(entry_import);
    }
    imports.finish_as_single_package_if_non_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use emulation_arm_core::ArmExecutionMode;
    use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectKind, EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract};
    use emulation_gba_machine::GbaMachineArm7tdmiPreparedMemoryEntryKind;

    fn test_control_entry_import(
        instruction_address: u32,
        instruction_count: u16,
    ) -> GbaMachineArm7tdmiPreparedControlEntryImport {
        GbaMachineArm7tdmiPreparedControlEntryImport::new_terminal_branch(
            instruction_address,
            ArmExecutionMode::Arm,
            instruction_count,
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(instruction_address),
                0xBAFF_FFFE,
                u64::from(instruction_address) + 12,
                u64::from(instruction_address) + 8,
            ),
        )
    }

    #[test]
    fn prepared_entry_import_batches_keep_only_globally_selected_duplicates() {
        let rejected_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1);
        let selected_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 3);
        let selected_first_batch_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0010, ArmExecutionMode::Thumb, 1);
        let rejected_block_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 1);
        let selected_block_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 4);

        let mut scratch = RuntimeGbaEffectGraphPreparedImportScratch::default();
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
            RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
                vec![
                    RuntimeGbaEffectGraphPreparedImportOutput::from_import_vectors(
                        vec![rejected_register_import, selected_first_batch_register_import],
                        vec![rejected_block_memory_import],
                    ),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_import_vectors(vec![rejected_register_import], vec![rejected_block_memory_import]),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_import_vectors(vec![selected_register_import], vec![selected_block_memory_import]),
                ]
                .into_boxed_slice(),
            ),
            3,
            2,
            &mut scratch,
        );

        assert_eq!(
            batches.static_prepared_register_entry_imports(),
            &[selected_register_import, selected_first_batch_register_import]
        );
        assert_eq!(batches.static_prepared_block_memory_entry_imports(), &[selected_block_memory_import]);
        assert_eq!(batches.batches().len(), 2);
        assert_eq!(
            batches.batches()[0].static_prepared_register_entry_imports(),
            &[selected_first_batch_register_import]
        );
        assert!(
            batches.batches()[0]
                .static_prepared_block_memory_entry_imports()
                .is_empty()
        );
        assert_eq!(batches.batches()[1].static_prepared_register_entry_imports(), &[selected_register_import]);
        assert_eq!(
            batches.batches()[1].static_prepared_block_memory_entry_imports(),
            &[selected_block_memory_import]
        );
    }

    #[test]
    fn prepared_entry_import_batches_keep_selected_control_duplicates() {
        let rejected_control_import = test_control_entry_import(0x0800_2000, 1);
        let selected_control_import = test_control_entry_import(0x0800_2000, 2);
        let selected_first_batch_control_import = test_control_entry_import(0x0800_2010, 1);

        let mut scratch = RuntimeGbaEffectGraphPreparedImportScratch::default();
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
            RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
                vec![
                    RuntimeGbaEffectGraphPreparedImportOutput::from_import_vectors_with_control(
                        Vec::new(),
                        Vec::new(),
                        vec![rejected_control_import, selected_first_batch_control_import],
                    ),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_import_vectors_with_control(Vec::new(), Vec::new(), vec![rejected_control_import]),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_import_vectors_with_control(Vec::new(), Vec::new(), vec![selected_control_import]),
                ]
                .into_boxed_slice(),
            ),
            0,
            0,
            &mut scratch,
        );

        assert_eq!(
            batches.static_prepared_control_entry_imports(),
            &[selected_control_import, selected_first_batch_control_import]
        );
        assert_eq!(batches.batches().len(), 2);
        assert_eq!(
            batches.batches()[0].static_prepared_control_entry_imports(),
            &[selected_first_batch_control_import]
        );
        assert_eq!(batches.batches()[1].static_prepared_control_entry_imports(), &[selected_control_import]);
    }

    #[test]
    fn parallel_prepared_entry_first_emission_deduplicates_within_raw_output() {
        let first_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1);
        let second_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0002, ArmExecutionMode::Thumb, 1);
        let first_block_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 1);
        let second_block_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_1002, ArmExecutionMode::Thumb, 1);

        let mut scratch = RuntimeGbaEffectGraphPreparedImportScratch::default();
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
            RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
                vec![
                    RuntimeGbaEffectGraphPreparedImportOutput::from_import_vectors(
                        vec![first_register_import, first_register_import],
                        vec![first_block_memory_import, first_block_memory_import],
                    ),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_import_vectors(vec![second_register_import], vec![second_block_memory_import]),
                ]
                .into_boxed_slice(),
            ),
            3,
            3,
            &mut scratch,
        );

        assert_eq!(
            batches.static_prepared_register_entry_imports(),
            &[first_register_import, second_register_import]
        );
        assert_eq!(
            batches.static_prepared_block_memory_entry_imports(),
            &[first_block_memory_import, second_block_memory_import]
        );
        assert_eq!(batches.batches().len(), 2);
        assert_eq!(batches.batches()[0].static_prepared_register_entry_imports(), &[first_register_import]);
        assert_eq!(batches.batches()[0].static_prepared_block_memory_entry_imports(), &[first_block_memory_import]);
        assert_eq!(batches.batches()[1].static_prepared_register_entry_imports(), &[second_register_import]);
        assert_eq!(batches.batches()[1].static_prepared_block_memory_entry_imports(), &[second_block_memory_import]);
    }

    #[test]
    fn prepared_entry_import_batches_drop_empty_raw_outputs() {
        let mut scratch = RuntimeGbaEffectGraphPreparedImportScratch::default();

        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
            RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(vec![RuntimeGbaEffectGraphPreparedImportOutput::default()].into_boxed_slice()),
            4,
            4,
            &mut scratch,
        );

        assert!(batches.batches().is_empty());
        assert!(batches.static_prepared_register_entry_imports().is_empty());
        assert!(batches.static_prepared_block_memory_entry_imports().is_empty());
        assert!(batches.static_prepared_control_entry_imports().is_empty());
    }

    #[test]
    fn prepared_entry_import_batches_carry_package_stats() {
        let register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 2);
        let memory_import_with_register = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_0004, ArmExecutionMode::Thumb, 1);
        let memory_import_without_register = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 3);
        let control_import = test_control_entry_import(0x0800_2000, 1);

        let mut scratch = RuntimeGbaEffectGraphPreparedImportScratch::default();
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
            RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
                vec![
                    RuntimeGbaEffectGraphPreparedImportOutput::from_test_package_import_vectors_with_control(
                        vec![register_import],
                        vec![memory_import_with_register],
                        Vec::new(),
                    ),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_test_package_import_vectors_with_control(
                        Vec::new(),
                        vec![memory_import_without_register],
                        Vec::new(),
                    ),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_test_package_import_vectors_with_control(Vec::new(), Vec::new(), vec![control_import]),
                ]
                .into_boxed_slice(),
            ),
            1,
            2,
            &mut scratch,
        );
        let package_stats = batches.package_stats();

        assert_eq!(package_stats.package_count(), 3);
        assert_eq!(package_stats.memory_package_count(), 2);
        assert_eq!(package_stats.memory_package_with_local_register_producer_count(), 1);
        assert_eq!(package_stats.memory_package_without_local_register_producer_count(), 1);
        assert_eq!(package_stats.control_only_package_count(), 1);
        assert_eq!(package_stats.dynamic_exit_package_count(), 1);
        assert_eq!(package_stats.import_instruction_count(), 6);
        assert_eq!(package_stats.memory_package_import_instruction_count(), 5);
        assert_eq!(package_stats.max_package_import_instruction_count(), 3);
        assert_eq!(package_stats.selection_instruction_budget(), 262_144);
        assert_eq!(package_stats.selected_package_count(), 2);
        assert_eq!(package_stats.selected_memory_package_count(), 1);
        assert_eq!(package_stats.selected_control_package_count(), 1);
        assert_eq!(package_stats.selected_dynamic_exit_package_count(), 1);
        assert_eq!(package_stats.selected_package_import_instruction_count(), 3);
        assert_eq!(package_stats.selected_memory_package_import_instruction_count(), 2);
        assert_eq!(package_stats.skipped_dependency_package_count(), 1);
        assert_eq!(package_stats.skipped_budget_package_count(), 0);
        assert_eq!(package_stats.skipped_budget_import_instruction_count(), 0);
    }

    #[test]
    fn prepared_package_selection_fills_budget_with_memory_before_control() {
        let control_import = test_control_entry_import(0x0800_9000, 8);
        let memory_packages = (0..4)
            .map(|package_index| {
                let instruction_address = 0x0800_0000 + package_index * 0x100;
                RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors_with_control(
                    vec![GbaMachineArm7tdmiPreparedRegisterEntryImport::new(
                        instruction_address,
                        ArmExecutionMode::Thumb,
                        u16::MAX,
                    )],
                    vec![GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_kind(
                        instruction_address,
                        ArmExecutionMode::Thumb,
                        GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
                        u16::MAX,
                    )],
                    Vec::new(),
                )
            })
            .chain(std::iter::once(
                RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors_with_control(Vec::new(), Vec::new(), vec![control_import]),
            ))
            .collect::<Vec<_>>();

        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_test_batches(memory_packages);
        let package_stats = batches.package_stats();

        assert_eq!(package_stats.selected_control_package_count(), 0);
        assert_eq!(package_stats.selected_memory_package_count(), 4);
        assert_eq!(package_stats.selected_package_count(), 4);
        assert_eq!(package_stats.selected_package_import_instruction_count(), u64::from(u16::MAX) * 4);
        assert_eq!(package_stats.skipped_budget_package_count(), 1);
        assert_eq!(package_stats.skipped_budget_import_instruction_count(), 8);
        assert_eq!(batches.selected_package_batches().len(), 4);
        assert!(
            batches.selected_package_batches()[0]
                .static_prepared_control_entry_imports()
                .is_empty()
        );
        assert_eq!(
            batches.selected_package_batches()[0]
                .static_prepared_block_memory_entry_imports()
                .len(),
            1
        );
    }

    #[test]
    fn loose_prepared_entry_import_outputs_do_not_claim_package_stats() {
        let loose_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 3);

        let mut scratch = RuntimeGbaEffectGraphPreparedImportScratch::default();
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
            RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
                vec![RuntimeGbaEffectGraphPreparedImportOutput::from_block_memory_entry_imports(vec![loose_memory_import])].into_boxed_slice(),
            ),
            0,
            1,
            &mut scratch,
        );

        assert_eq!(batches.static_prepared_block_memory_entry_imports(), &[loose_memory_import]);
        assert_eq!(batches.package_stats(), RuntimeGbaEffectGraphPreparedPackageStats::default());
    }

    #[test]
    fn self_contained_block_memory_import_outputs_claim_selected_packages() {
        let push_layout = EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
            EffectGraphMemoryEffectKind::BlockWrite,
            13,
            0x4010,
            0x0000_0000_0000_5410,
            4,
            2,
            false,
            true,
            true,
        );
        let push_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            0x0800_1000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            push_layout,
        );

        let mut scratch = RuntimeGbaEffectGraphPreparedImportScratch::default();
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
            RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
                vec![RuntimeGbaEffectGraphPreparedImportOutput::from_self_contained_block_memory_entry_imports(vec![push_import])].into_boxed_slice(),
            ),
            0,
            1,
            &mut scratch,
        );
        let package_stats = batches.package_stats();

        assert_eq!(package_stats.memory_package_without_local_register_producer_count(), 1);
        assert_eq!(package_stats.selected_memory_package_count(), 1);
        assert_eq!(package_stats.selected_memory_package_import_instruction_count(), 1);
        assert_eq!(package_stats.skipped_dependency_package_count(), 0);
        assert_eq!(batches.selected_package_batches().len(), 1);
        assert_eq!(
            batches.selected_package_batches()[0].static_prepared_block_memory_entry_imports(),
            &[push_import]
        );
    }

    #[test]
    fn selected_package_batches_drop_globally_dominated_memory_imports() {
        let memory_layout = EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 0, 1u16 << 2, 2, 4, 1);
        let one_op_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            0x0800_1000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            1,
            memory_layout,
        );
        let two_op_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            0x0800_1000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            memory_layout,
        );

        let mut scratch = RuntimeGbaEffectGraphPreparedImportScratch::default();
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
            RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
                vec![
                    RuntimeGbaEffectGraphPreparedImportOutput::from_self_contained_block_memory_entry_imports(vec![one_op_import]),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_self_contained_block_memory_entry_imports(vec![two_op_import]),
                ]
                .into_boxed_slice(),
            ),
            0,
            2,
            &mut scratch,
        );

        assert_eq!(batches.static_prepared_block_memory_entry_imports(), &[two_op_import]);
        assert_eq!(batches.selected_package_batches().len(), 1);
        assert_eq!(
            batches.selected_package_batches()[0].static_prepared_block_memory_entry_imports(),
            &[two_op_import]
        );
    }

    #[test]
    fn selected_package_batches_replace_register_imports_dominated_by_global_memory_imports() {
        let entry_address = 0x0800_1000;
        let register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(entry_address, ArmExecutionMode::Thumb, 1);
        let memory_layout = EffectGraphMemoryEffectLayout::block_memory_with_kind(EffectGraphMemoryEffectKind::BlockWrite, 0, 1u16 << 2, 2, 4, 1);
        let memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout(
            entry_address,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::BlockMemory,
            2,
            memory_layout,
        );

        let mut scratch = RuntimeGbaEffectGraphPreparedImportScratch::default();
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
            RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
                vec![
                    RuntimeGbaEffectGraphPreparedImportOutput::from_test_package_import_vectors_with_control(vec![register_import], Vec::new(), Vec::new()),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_self_contained_block_memory_entry_imports(vec![memory_import]),
                ]
                .into_boxed_slice(),
            ),
            1,
            1,
            &mut scratch,
        );

        assert_eq!(batches.static_prepared_register_entry_imports(), &[register_import]);
        assert_eq!(batches.static_prepared_block_memory_entry_imports(), &[memory_import]);
        assert_eq!(batches.batches().len(), 1);
        assert!(
            batches.batches()[0]
                .static_prepared_register_entry_imports()
                .is_empty()
        );
        assert_eq!(batches.batches()[0].static_prepared_block_memory_entry_imports(), &[memory_import]);
        assert_eq!(batches.selected_package_batches().len(), 1);
        assert!(
            batches.selected_package_batches()[0]
                .static_prepared_register_entry_imports()
                .is_empty()
        );
        assert_eq!(
            batches.selected_package_batches()[0].static_prepared_block_memory_entry_imports(),
            &[memory_import]
        );
    }

    #[test]
    fn seeded_baseline_batches_include_dynamic_exit_terminal_branch_seed() {
        let entry_address = 0x0800_1000;
        let memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
            entry_address,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiPreparedMemoryEntryKind::DirectMemory,
            2,
            EffectGraphMemoryEffectLayout::direct_read(3, 0, 2, 0),
            EffectGraphPreparedExitContract::conditional_branch(
                u64::from(entry_address + 4),
                0xD1FC,
                u64::from(entry_address + 10),
                u64::from(entry_address + 4),
            ),
        );
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_test_batches(vec![
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(Vec::new(), vec![memory_import]),
        ]);

        let seed_batches = batches.clone_shared_batches_containing_seed_addresses(&[], &[u64::from(entry_address + 4)]);

        assert_eq!(seed_batches.len(), 1);
        assert_eq!(seed_batches[0].static_prepared_block_memory_entry_imports(), &[memory_import]);
    }

    #[test]
    fn selected_package_batches_preserve_package_units_before_publication_filtering() {
        let register_only_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 2);
        let memory_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0100, ArmExecutionMode::Thumb, 3);
        let memory_import_with_register = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_0104, ArmExecutionMode::Thumb, 3);
        let memory_import_without_register = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_0200, ArmExecutionMode::Thumb, 1);
        let loose_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_0300, ArmExecutionMode::Thumb, 1);

        let mut scratch = RuntimeGbaEffectGraphPreparedImportScratch::default();
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
            RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
                vec![
                    RuntimeGbaEffectGraphPreparedImportOutput::from_test_package_import_vectors_with_control(
                        vec![register_only_import],
                        Vec::new(),
                        Vec::new(),
                    ),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_test_package_import_vectors_with_control(
                        vec![memory_register_import],
                        vec![memory_import_with_register],
                        Vec::new(),
                    ),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_test_package_import_vectors_with_control(
                        Vec::new(),
                        vec![memory_import_without_register],
                        Vec::new(),
                    ),
                    RuntimeGbaEffectGraphPreparedImportOutput::from_block_memory_entry_imports(vec![loose_memory_import]),
                ]
                .into_boxed_slice(),
            ),
            2,
            3,
            &mut scratch,
        );

        let selected_package_batches = batches.selected_package_batches();

        assert_eq!(selected_package_batches.len(), 2);
        assert_eq!(selected_package_batches[0].static_prepared_register_entry_imports(), &[memory_register_import]);
        assert_eq!(
            selected_package_batches[0].static_prepared_block_memory_entry_imports(),
            &[memory_import_with_register]
        );
        assert_eq!(selected_package_batches[1].static_prepared_register_entry_imports(), &[register_only_import]);
        assert!(
            selected_package_batches[1]
                .static_prepared_block_memory_entry_imports()
                .is_empty()
        );
    }

    #[test]
    fn prepared_package_stats_prioritize_dependency_complete_memory_packages_with_budget() {
        let candidates = [
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(true, false, false, 100),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(true, true, false, 262_140),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(false, true, false, 1),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(false, false, true, 4),
            RuntimeGbaEffectGraphPreparedPackageCandidate::from_test_parts(true, false, false, 8),
        ];

        let package_stats = RuntimeGbaEffectGraphPreparedPackageStats::from_candidates(&candidates);

        assert_eq!(package_stats.package_count(), 5);
        assert_eq!(package_stats.memory_package_count(), 2);
        assert_eq!(package_stats.memory_package_with_local_register_producer_count(), 1);
        assert_eq!(package_stats.memory_package_without_local_register_producer_count(), 1);
        assert_eq!(package_stats.dynamic_exit_package_count(), 1);
        assert_eq!(package_stats.selected_package_count(), 3);
        assert_eq!(package_stats.selected_memory_package_count(), 0);
        assert_eq!(package_stats.selected_control_package_count(), 1);
        assert_eq!(package_stats.selected_dynamic_exit_package_count(), 1);
        assert_eq!(package_stats.selected_package_import_instruction_count(), 112);
        assert_eq!(package_stats.selected_memory_package_import_instruction_count(), 0);
        assert_eq!(package_stats.skipped_dependency_package_count(), 1);
        assert_eq!(package_stats.skipped_budget_package_count(), 0);
        assert_eq!(package_stats.skipped_budget_import_instruction_count(), 0);
    }

    #[test]
    fn combine_prepared_import_outputs_passes_through_non_empty_side() {
        let register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1);
        let first_outputs = RuntimeGbaEffectGraphPreparedImportRawOutputs::default();
        let second_outputs = RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
            vec![RuntimeGbaEffectGraphPreparedImportOutput::from_import_vectors(
                vec![register_import],
                Vec::new(),
            )]
            .into_boxed_slice(),
        );
        let second_output_pointer = second_outputs.outputs.as_ptr();

        let combined_outputs = combine_prepared_import_outputs(first_outputs, second_outputs);

        assert_eq!(combined_outputs.outputs.as_ptr(), second_output_pointer);
        assert_eq!(combined_outputs.outputs().len(), 1);
        assert_eq!(combined_outputs.register_entry_import_count, 1);
        assert_eq!(combined_outputs.block_memory_entry_import_count, 0);
        assert_eq!(combined_outputs.control_entry_import_count, 0);
    }

    #[test]
    fn prepared_entry_import_batches_handle_raw_order_regressions() {
        let low_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0010, ArmExecutionMode::Thumb, 1);
        let high_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0100, ArmExecutionMode::Thumb, 1);
        let low_block_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_1010, ArmExecutionMode::Thumb, 1);
        let high_block_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_1100, ArmExecutionMode::Thumb, 1);

        let mut scratch = RuntimeGbaEffectGraphPreparedImportScratch::default();
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_raw_outputs(
            RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
                vec![RuntimeGbaEffectGraphPreparedImportOutput::from_import_vectors(
                    vec![high_register_import, low_register_import],
                    vec![high_block_memory_import, low_block_memory_import],
                )]
                .into_boxed_slice(),
            ),
            2,
            2,
            &mut scratch,
        );

        assert_eq!(batches.static_prepared_register_entry_imports(), &[low_register_import, high_register_import]);
        assert_eq!(
            batches.static_prepared_block_memory_entry_imports(),
            &[low_block_memory_import, high_block_memory_import]
        );
        assert_eq!(
            batches.batches()[0].static_prepared_register_entry_imports(),
            &[high_register_import, low_register_import]
        );
        assert_eq!(
            batches.batches()[0].static_prepared_block_memory_entry_imports(),
            &[high_block_memory_import, low_block_memory_import]
        );
    }

    #[test]
    fn cloned_prepared_entry_import_batches_share_flat_import_vectors() {
        let register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1);
        let block_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 2);
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_test_batches(vec![
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(vec![register_import], vec![block_memory_import]),
        ]);

        let cloned_batches = batches.clone();

        assert!(Arc::ptr_eq(
            &batches.static_prepared_register_entry_imports,
            &cloned_batches.static_prepared_register_entry_imports
        ));
        assert!(Arc::ptr_eq(
            &batches.static_prepared_block_memory_entry_imports,
            &cloned_batches.static_prepared_block_memory_entry_imports
        ));
        assert_eq!(cloned_batches.static_prepared_register_entry_imports(), &[register_import]);
        assert_eq!(cloned_batches.static_prepared_block_memory_entry_imports(), &[block_memory_import]);
    }

    #[test]
    fn capped_selected_package_batches_share_storage_when_everything_fits() {
        let register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_0000, ArmExecutionMode::Thumb, 1);
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_test_batches(vec![
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(vec![register_import], Vec::new()),
        ]);

        let shared_selected_batches = batches.clone_shared_selected_package_batches_up_to_instruction_budget(1);

        assert!(Arc::ptr_eq(&shared_selected_batches, &batches.selected_package_batches));
        assert_eq!(shared_selected_batches[0].static_prepared_register_entry_imports(), &[register_import]);
    }

    #[test]
    fn cloned_seed_batches_keep_packages_containing_runtime_seed_addresses() {
        let thumb_register_import = GbaMachineArm7tdmiPreparedRegisterEntryImport::new(0x0800_1000, ArmExecutionMode::Thumb, 3);
        let thumb_memory_import = GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new(0x0800_2000, ArmExecutionMode::Thumb, 2);
        let arm_control_import = test_control_entry_import(0x0800_3000, 2);
        let batches = RuntimeGbaEffectGraphPreparedEntryImportBatches::from_test_batches(vec![
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(vec![thumb_register_import], Vec::new()),
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors(Vec::new(), vec![thumb_memory_import]),
            RuntimeGbaEffectGraphPreparedEntryImportBatch::from_test_import_vectors_with_control(Vec::new(), Vec::new(), vec![arm_control_import]),
        ]);

        let seeded_batches = batches.clone_shared_batches_containing_seed_addresses(&[0x0800_3004], &[0x0800_1002]);

        assert_eq!(seeded_batches.len(), 2);
        assert_eq!(seeded_batches[0].static_prepared_register_entry_imports(), &[thumb_register_import]);
        assert_eq!(seeded_batches[1].static_prepared_control_entry_imports(), &[arm_control_import]);
    }
}
