use crate::{
    EffectGraphBlock, EffectGraphBuildReport, EffectGraphDependencyRange, EffectGraphDependencyRecord, EffectGraphExecutionSnapshot,
    EffectGraphPipelineParallelism, EffectGraphPipelinePartitioning, EffectGraphPipelineStageDescriptor, EffectGraphRegionIndex,
    EffectGraphRepresentationFamily, EffectGraphSummaryBundle, EffectGraphSummaryBundleIndexScratch, EffectGraphSummaryBundleIndexes, EffectGraphSummaryRecord,
    EffectGraphSummaryStatus, EffectInstructionSet,
};
use rayon::prelude::*;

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

pub fn build_effect_graph_summary_bundle_from_blocks(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    build_report: &EffectGraphBuildReport,
    instruction_set: EffectInstructionSet,
    generation: u64,
) -> EffectGraphSummaryBundle {
    let mut index_scratch = EffectGraphSummaryBundleIndexScratch::default();

    build_effect_graph_summary_bundle_from_blocks_with_index_scratch(snapshot, build_report, instruction_set, generation, &mut index_scratch)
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
    let mut index_scratch = EffectGraphSummaryBundleIndexScratch::default();

    build_effect_graph_summary_bundle_from_blocks_with_partitioning_and_index_scratch(
        snapshot,
        build_report,
        instruction_set,
        generation,
        partitioning,
        &mut index_scratch,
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

    let local_outputs: Vec<_> = blocks
        .par_chunks(partitioning.target_items_per_partition())
        .map(|block_range| collect_summary_build_output_from_blocks(snapshot, block_range, instruction_set, generation))
        .collect();
    let mut output = EffectGraphSummaryBuildOutput::default();
    for local_output in local_outputs {
        output.append(local_output);
    }

    output.into_bundle_with_index_scratch(generation, index_scratch)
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
        assert_eq!(stage.transition_kind(), EffectGraphPipelineTransitionKind::Shortcut);
        assert!(!stage.should_run_parallel(4));
        assert!(stage.should_run_parallel(5));
    }
}
