use crate::{
    EffectGraphBlock, EffectGraphBuildReport, EffectGraphDependencyRange, EffectGraphDependencyRecord, EffectGraphExecutionSnapshot,
    EffectGraphPipelineParallelism, EffectGraphPipelinePartitioning, EffectGraphPipelineStageDescriptor, EffectGraphRegionIndex,
    EffectGraphRepresentationFamily, EffectGraphSummaryBundle, EffectGraphSummaryBundleIndexScratch, EffectGraphSummaryBundleIndexes, EffectGraphSummaryRecord,
    EffectGraphSummaryStatus, EffectInstructionSet,
};
use common_types::ScratchVec;
use rayon::prelude::*;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphSummaryBundleBuildScratch {
    summaries: ScratchVec<EffectGraphSummaryRecord>,
    dependencies: ScratchVec<EffectGraphDependencyRecord>,
    index_scratch: EffectGraphSummaryBundleIndexScratch,
}

impl EffectGraphSummaryBundleBuildScratch {
    pub fn reset_for_block_count(
        &mut self,
        block_count: usize,
    ) {
        self.reset_for_output_counts(block_count, block_count);
    }

    fn reset_for_output_counts(
        &mut self,
        summary_count: usize,
        dependency_count: usize,
    ) {
        self.summaries.reset_with_min_capacity(summary_count);
        self.dependencies.reset_with_min_capacity(dependency_count);
    }

    fn push_dependency(
        &mut self,
        dependency: EffectGraphDependencyRecord,
    ) {
        self.dependencies.push(dependency);
    }

    fn push_summary(
        &mut self,
        summary: EffectGraphSummaryRecord,
    ) {
        self.summaries.push(summary);
    }

    fn dependency_count(&self) -> usize {
        self.dependencies.len()
    }

    fn append_output(
        &mut self,
        mut output: EffectGraphSummaryBuildOutput,
    ) {
        let dependency_offset = self.dependencies.len() as u32;
        for summary in output.summaries.drain(..) {
            let dependency_range = summary.dependency_range();
            self.summaries
                .push(summary.with_dependency_range(EffectGraphDependencyRange::new(
                    dependency_range.start().saturating_add(dependency_offset),
                    dependency_range.len(),
                )));
        }
        for dependency in output.dependencies.drain(..) {
            self.dependencies.push(dependency);
        }
    }

    fn append_output_shards(
        &mut self,
        output_shards: EffectGraphSummaryBuildOutputShards,
    ) {
        self.reset_for_output_counts(output_shards.summary_count, output_shards.dependency_count);
        for shard in output_shards.shards {
            self.append_output(shard);
        }
    }

    fn freeze_bundle(
        &mut self,
        generation: u64,
    ) -> EffectGraphSummaryBundle {
        let summaries = self.summaries.as_slice().to_vec();
        let dependencies = self.dependencies.as_slice().to_vec();
        let indexes = EffectGraphSummaryBundleIndexes::from_summaries_with_scratch(&summaries, &mut self.index_scratch);

        EffectGraphSummaryBundle::from_indexes(generation, summaries, dependencies, indexes)
    }
}

#[derive(Debug, Default)]
struct EffectGraphSummaryBuildOutput {
    summaries: Vec<EffectGraphSummaryRecord>,
    dependencies: Vec<EffectGraphDependencyRecord>,
}

impl EffectGraphSummaryBuildOutput {
    fn into_bundle_with_index_scratch(
        self,
        generation: u64,
        index_scratch: &mut EffectGraphSummaryBundleIndexScratch,
    ) -> EffectGraphSummaryBundle {
        let indexes = EffectGraphSummaryBundleIndexes::from_summaries_with_scratch(&self.summaries, index_scratch);

        EffectGraphSummaryBundle::from_indexes(generation, self.summaries, self.dependencies, indexes)
    }

    fn append(
        &mut self,
        mut other: Self,
    ) {
        let dependency_offset = self.dependencies.len() as u32;
        self.summaries.extend(other.summaries.drain(..).map(|summary| {
            let dependency_range = summary.dependency_range();
            summary.with_dependency_range(EffectGraphDependencyRange::new(
                dependency_range.start().saturating_add(dependency_offset),
                dependency_range.len(),
            ))
        }));
        self.dependencies.append(&mut other.dependencies);
    }
}

#[derive(Debug, Default)]
struct EffectGraphSummaryBuildOutputShards {
    shards: Vec<EffectGraphSummaryBuildOutput>,
    summary_count: usize,
    dependency_count: usize,
}

impl EffectGraphSummaryBuildOutputShards {
    fn from_shards(shards: Vec<EffectGraphSummaryBuildOutput>) -> Self {
        let summary_count = shards.iter().map(|shard| shard.summaries.len()).sum();
        let dependency_count = shards.iter().map(|shard| shard.dependencies.len()).sum();

        Self {
            shards,
            summary_count,
            dependency_count,
        }
    }

    fn into_output(self) -> EffectGraphSummaryBuildOutput {
        let mut output = EffectGraphSummaryBuildOutput {
            summaries: Vec::with_capacity(self.summary_count),
            dependencies: Vec::with_capacity(self.dependency_count),
        };
        for shard in self.shards {
            output.append(shard);
        }

        output
    }

    fn into_bundle_with_index_scratch(
        self,
        generation: u64,
        index_scratch: &mut EffectGraphSummaryBundleIndexScratch,
    ) -> EffectGraphSummaryBundle {
        self.into_output()
            .into_bundle_with_index_scratch(generation, index_scratch)
    }
}

pub fn build_effect_graph_summary_bundle_from_blocks(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    build_report: &EffectGraphBuildReport,
    instruction_set: EffectInstructionSet,
    generation: u64,
) -> EffectGraphSummaryBundle {
    let mut build_scratch = EffectGraphSummaryBundleBuildScratch::default();

    build_effect_graph_summary_bundle_from_blocks_with_build_scratch(snapshot, build_report, instruction_set, generation, &mut build_scratch)
}

pub fn build_effect_graph_summary_bundle_from_blocks_with_index_scratch(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    build_report: &EffectGraphBuildReport,
    instruction_set: EffectInstructionSet,
    generation: u64,
    index_scratch: &mut EffectGraphSummaryBundleIndexScratch,
) -> EffectGraphSummaryBundle {
    let output = collect_summary_build_output_from_blocks(snapshot, build_report.blocks(), instruction_set, generation);

    output.into_bundle_with_index_scratch(generation, index_scratch)
}

pub fn build_effect_graph_summary_bundle_from_blocks_with_build_scratch(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    build_report: &EffectGraphBuildReport,
    instruction_set: EffectInstructionSet,
    generation: u64,
    build_scratch: &mut EffectGraphSummaryBundleBuildScratch,
) -> EffectGraphSummaryBundle {
    collect_summary_build_output_from_blocks_into_scratch(snapshot, build_report.blocks(), instruction_set, generation, build_scratch);

    build_scratch.freeze_bundle(generation)
}

pub fn effect_graph_summary_bundle_build_stage(partitioning: EffectGraphPipelinePartitioning) -> EffectGraphPipelineStageDescriptor {
    EffectGraphPipelineStageDescriptor::new(
        EffectGraphRepresentationFamily::FlowGraph,
        EffectGraphRepresentationFamily::PublishedPlanSet,
        EffectGraphPipelineParallelism::partitioned(partitioning),
    )
}

pub fn build_effect_graph_summary_bundle_from_blocks_parallel(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    build_report: &EffectGraphBuildReport,
    instruction_set: EffectInstructionSet,
    generation: u64,
    target_blocks_per_range: usize,
    parallel_min_ranges: usize,
) -> EffectGraphSummaryBundle {
    build_effect_graph_summary_bundle_from_blocks_with_partitioning(
        snapshot,
        build_report,
        instruction_set,
        generation,
        EffectGraphPipelinePartitioning::new(target_blocks_per_range, parallel_min_ranges),
    )
}

pub fn build_effect_graph_summary_bundle_from_blocks_with_partitioning(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    build_report: &EffectGraphBuildReport,
    instruction_set: EffectInstructionSet,
    generation: u64,
    partitioning: EffectGraphPipelinePartitioning,
) -> EffectGraphSummaryBundle {
    let mut build_scratch = EffectGraphSummaryBundleBuildScratch::default();

    build_effect_graph_summary_bundle_from_blocks_with_partitioning_and_build_scratch(
        snapshot,
        build_report,
        instruction_set,
        generation,
        partitioning,
        &mut build_scratch,
    )
}

pub fn build_effect_graph_summary_bundle_from_blocks_with_partitioning_and_index_scratch(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    build_report: &EffectGraphBuildReport,
    instruction_set: EffectInstructionSet,
    generation: u64,
    partitioning: EffectGraphPipelinePartitioning,
    index_scratch: &mut EffectGraphSummaryBundleIndexScratch,
) -> EffectGraphSummaryBundle {
    let blocks = build_report.blocks();
    if !effect_graph_summary_bundle_build_stage(partitioning).should_run_parallel(blocks.len()) {
        return build_effect_graph_summary_bundle_from_blocks_with_index_scratch(snapshot, build_report, instruction_set, generation, index_scratch);
    }

    collect_summary_build_output_shards_from_blocks(snapshot, blocks, instruction_set, generation, partitioning)
        .into_bundle_with_index_scratch(generation, index_scratch)
}

pub fn build_effect_graph_summary_bundle_from_blocks_with_partitioning_and_build_scratch(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    build_report: &EffectGraphBuildReport,
    instruction_set: EffectInstructionSet,
    generation: u64,
    partitioning: EffectGraphPipelinePartitioning,
    build_scratch: &mut EffectGraphSummaryBundleBuildScratch,
) -> EffectGraphSummaryBundle {
    let blocks = build_report.blocks();
    if !effect_graph_summary_bundle_build_stage(partitioning).should_run_parallel(blocks.len()) {
        return build_effect_graph_summary_bundle_from_blocks_with_build_scratch(snapshot, build_report, instruction_set, generation, build_scratch);
    }

    let output_shards = collect_summary_build_output_shards_from_blocks(snapshot, blocks, instruction_set, generation, partitioning);
    build_scratch.append_output_shards(output_shards);

    build_scratch.freeze_bundle(generation)
}

fn collect_summary_build_output_shards_from_blocks(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    blocks: &[EffectGraphBlock],
    instruction_set: EffectInstructionSet,
    generation: u64,
    partitioning: EffectGraphPipelinePartitioning,
) -> EffectGraphSummaryBuildOutputShards {
    let shards: Vec<EffectGraphSummaryBuildOutput> = blocks
        .par_chunks(partitioning.target_items_per_partition())
        .map(|block_range| collect_summary_build_output_from_blocks(snapshot, block_range, instruction_set, generation))
        .collect();

    EffectGraphSummaryBuildOutputShards::from_shards(shards)
}

fn collect_summary_build_output_from_blocks_into_scratch(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    blocks: &[EffectGraphBlock],
    instruction_set: EffectInstructionSet,
    generation: u64,
    build_scratch: &mut EffectGraphSummaryBundleBuildScratch,
) {
    build_scratch.reset_for_block_count(blocks.len());
    let mut region_cursor = 0usize;

    for block in blocks {
        while snapshot
            .executable_regions()
            .get(region_cursor)
            .is_some_and(|region| region.end_address_exclusive() <= block.start_address())
        {
            region_cursor = region_cursor.saturating_add(1);
        }

        let Some(region) = snapshot.executable_regions().get(region_cursor).copied() else {
            continue;
        };
        if block.start_address() < region.base_address() || block.end_address_exclusive() > region.end_address_exclusive() {
            continue;
        }

        let start_offset = block.start_address().saturating_sub(region.base_address());
        let byte_count = block
            .end_address_exclusive()
            .saturating_sub(block.start_address());
        if start_offset > u64::from(u32::MAX) || byte_count > u64::from(u32::MAX) {
            continue;
        }

        let region_index = EffectGraphRegionIndex::new(region_cursor as u32);
        let dependency_start = build_scratch.dependency_count() as u32;
        build_scratch.push_dependency(EffectGraphDependencyRecord::new(
            region_index,
            start_offset as u32,
            byte_count as u32,
            region.generation(),
        ));
        build_scratch.push_summary(EffectGraphSummaryRecord::new_with_memory_effect_kind_mask(
            block.start_address(),
            block.end_address_exclusive(),
            instruction_set,
            block.instruction_count().min(u32::MAX as usize) as u32,
            block.memory_effect_instruction_count().min(u32::MAX as usize) as u32,
            block.has_memory_effect(),
            block.memory_effect_kind_mask(),
            block.memory_effect_register_mask(),
            block.memory_effect_pattern(),
            block.memory_effect_layout(),
            block.first_memory_effect_address(),
            block.is_straight_line_optimizable_candidate(),
            generation,
            EffectGraphSummaryStatus::Valid,
            EffectGraphDependencyRange::new(dependency_start, 1),
        ));
    }
}

fn collect_summary_build_output_from_blocks(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    blocks: &[EffectGraphBlock],
    instruction_set: EffectInstructionSet,
    generation: u64,
) -> EffectGraphSummaryBuildOutput {
    let mut output = EffectGraphSummaryBuildOutput {
        summaries: Vec::with_capacity(blocks.len()),
        dependencies: Vec::with_capacity(blocks.len()),
    };
    let mut region_cursor = 0usize;

    for block in blocks {
        while snapshot
            .executable_regions()
            .get(region_cursor)
            .is_some_and(|region| region.end_address_exclusive() <= block.start_address())
        {
            region_cursor = region_cursor.saturating_add(1);
        }

        let Some(region) = snapshot.executable_regions().get(region_cursor).copied() else {
            continue;
        };
        if block.start_address() < region.base_address() || block.end_address_exclusive() > region.end_address_exclusive() {
            continue;
        }

        let start_offset = block.start_address().saturating_sub(region.base_address());
        let byte_count = block
            .end_address_exclusive()
            .saturating_sub(block.start_address());
        if start_offset > u64::from(u32::MAX) || byte_count > u64::from(u32::MAX) {
            continue;
        }

        let region_index = EffectGraphRegionIndex::new(region_cursor as u32);
        let dependency_start = output.dependencies.len() as u32;
        output.dependencies.push(EffectGraphDependencyRecord::new(
            region_index,
            start_offset as u32,
            byte_count as u32,
            region.generation(),
        ));
        output
            .summaries
            .push(EffectGraphSummaryRecord::new_with_memory_effect_kind_mask(
                block.start_address(),
                block.end_address_exclusive(),
                instruction_set,
                block.instruction_count().min(u32::MAX as usize) as u32,
                block.memory_effect_instruction_count().min(u32::MAX as usize) as u32,
                block.has_memory_effect(),
                block.memory_effect_kind_mask(),
                block.memory_effect_register_mask(),
                block.memory_effect_pattern(),
                block.memory_effect_layout(),
                block.first_memory_effect_address(),
                block.is_straight_line_optimizable_candidate(),
                generation,
                EffectGraphSummaryStatus::Valid,
                EffectGraphDependencyRange::new(dependency_start, 1),
            ));
    }

    output
}

#[cfg(test)]
mod tests {
    use crate::{EffectGraphPipelinePartitioning, EffectGraphPipelineTransitionKind, EffectGraphRepresentationFamily, effect_graph_summary_bundle_build_stage};

    #[test]
    fn summary_bundle_build_stage_marks_current_flow_to_published_shortcut() {
        let stage = effect_graph_summary_bundle_build_stage(EffectGraphPipelinePartitioning::new(4, 2));

        assert_eq!(stage.input_family(), EffectGraphRepresentationFamily::FlowGraph);
        assert_eq!(stage.output_family(), EffectGraphRepresentationFamily::PublishedPlanSet);
        assert_eq!(stage.transition_kind(), EffectGraphPipelineTransitionKind::TemporaryShortcut);
        assert!(!stage.should_run_parallel(4));
        assert!(stage.should_run_parallel(5));
    }
}
