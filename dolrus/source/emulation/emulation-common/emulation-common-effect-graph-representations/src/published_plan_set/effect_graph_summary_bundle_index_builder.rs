use crate::{
    EffectGraphExecutableEffectBlockHandle, EffectGraphExecutableEffectBlockRecord, EffectGraphExecutableSpanRecord, EffectGraphMemoryEffectPattern,
    EffectGraphSummaryBundleIndexScratch, EffectGraphSummaryBundleIndexes, EffectGraphSummaryHandle, EffectGraphSummaryLookupRecord, EffectGraphSummaryRecord,
};

pub(crate) fn build_effect_graph_summary_bundle_indexes(summaries: &[EffectGraphSummaryRecord]) -> EffectGraphSummaryBundleIndexes {
    let mut scratch = EffectGraphSummaryBundleIndexScratch::default();

    build_effect_graph_summary_bundle_indexes_with_scratch(summaries, &mut scratch)
}

pub(crate) fn build_effect_graph_summary_bundle_indexes_with_scratch(
    summaries: &[EffectGraphSummaryRecord],
    scratch: &mut EffectGraphSummaryBundleIndexScratch,
) -> EffectGraphSummaryBundleIndexes {
    scratch.reset_for_summary_count(summaries.len());
    build_lookup_records(summaries, scratch);
    build_executable_spans(summaries, scratch);

    scratch.freeze_indexes()
}

fn build_lookup_records(
    summaries: &[EffectGraphSummaryRecord],
    scratch: &mut EffectGraphSummaryBundleIndexScratch,
) {
    for (summary_index, summary) in summaries.iter().enumerate() {
        scratch.push_lookup_record(EffectGraphSummaryLookupRecord::new(
            summary.entry_address(),
            summary.end_address_exclusive(),
            summary.instruction_set(),
            EffectGraphSummaryHandle::new(summary_index as u32),
        ));
    }
    scratch.sort_lookup_records();
}

fn build_executable_spans(
    summaries: &[EffectGraphSummaryRecord],
    scratch: &mut EffectGraphSummaryBundleIndexScratch,
) {
    for (summary_index, summary) in summaries.iter().copied().enumerate() {
        if !summary.is_straight_line_optimizable_candidate() {
            continue;
        }

        let summary_handle = EffectGraphSummaryHandle::new(summary_index as u32);
        let mut entry_span = EffectGraphExecutableSpanRecord::from_summary(summary_handle, summary);
        if let Some(effect_block_handle) = append_executable_effect_block_for_span(scratch, entry_span) {
            entry_span = entry_span.with_executable_effect_block_handle(effect_block_handle);
        }
        scratch.push_executable_span(entry_span);
        if let Some(memory_tail_span) = EffectGraphExecutableSpanRecord::from_summary_first_memory_effect(summary_handle, summary) {
            let mut memory_tail_span = memory_tail_span;
            if let Some(effect_block_handle) = append_executable_effect_block_for_span(scratch, memory_tail_span) {
                memory_tail_span = memory_tail_span.with_executable_effect_block_handle(effect_block_handle);
            }
            scratch.push_executable_span(memory_tail_span);
        }
    }
}

fn append_executable_effect_block_for_span(
    scratch: &mut EffectGraphSummaryBundleIndexScratch,
    span: EffectGraphExecutableSpanRecord,
) -> Option<EffectGraphExecutableEffectBlockHandle> {
    if !span_can_have_executable_effect_block(span) {
        return None;
    }

    scratch.push_executable_effect_block(EffectGraphExecutableEffectBlockRecord::from_span(span))
}

fn span_can_have_executable_effect_block(span: EffectGraphExecutableSpanRecord) -> bool {
    if span.first_memory_effect_address() != Some(span.entry_address()) {
        return false;
    }

    matches!(
        span.memory_effect_pattern(),
        EffectGraphMemoryEffectPattern::FillCandidate
            | EffectGraphMemoryEffectPattern::TableInitCandidate
            | EffectGraphMemoryEffectPattern::CopyCandidate
            | EffectGraphMemoryEffectPattern::BlockMemoryCandidate
    )
}
