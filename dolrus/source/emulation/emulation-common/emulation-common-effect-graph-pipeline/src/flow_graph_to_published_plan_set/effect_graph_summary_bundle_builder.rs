use crate::{
    EffectGraphBlock, EffectGraphBuildReport, EffectGraphDependencyRange, EffectGraphDependencyRecord, EffectGraphExecutionSnapshot, EffectGraphRegionIndex,
    EffectGraphSummaryBundle, EffectGraphSummaryRecord, EffectGraphSummaryStatus, EffectInstructionSet,
};
use rayon::prelude::*;

#[derive(Debug, Default)]
struct EffectGraphSummaryBuildOutput {
    summaries: Vec<EffectGraphSummaryRecord>,
    dependencies: Vec<EffectGraphDependencyRecord>,
}

impl EffectGraphSummaryBuildOutput {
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
    let output = collect_summary_build_output_from_blocks(snapshot, build_report.blocks(), instruction_set, generation);

    EffectGraphSummaryBundle::new(generation, output.summaries, output.dependencies)
}

pub fn build_effect_graph_summary_bundle_from_blocks_parallel(
    snapshot: &EffectGraphExecutionSnapshot<'_>,
    build_report: &EffectGraphBuildReport,
    instruction_set: EffectInstructionSet,
    generation: u64,
    target_blocks_per_range: usize,
    parallel_min_ranges: usize,
) -> EffectGraphSummaryBundle {
    let target_blocks_per_range = target_blocks_per_range.max(1);
    let blocks = build_report.blocks();
    if blocks.len() < target_blocks_per_range.saturating_mul(parallel_min_ranges.max(1)) {
        return build_effect_graph_summary_bundle_from_blocks(snapshot, build_report, instruction_set, generation);
    }

    let local_outputs: Vec<_> = blocks
        .par_chunks(target_blocks_per_range)
        .map(|block_range| collect_summary_build_output_from_blocks(snapshot, block_range, instruction_set, generation))
        .collect();
    let mut output = EffectGraphSummaryBuildOutput::default();
    for local_output in local_outputs {
        output.append(local_output);
    }

    EffectGraphSummaryBundle::new(generation, output.summaries, output.dependencies)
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
