use crate::{
    EffectGraphExecutableEffectBlockHandle, EffectGraphExecutableEffectBlockRecord, EffectGraphExecutableSpanRecord, EffectGraphMemoryEffectPattern,
    EffectGraphSummaryBundleIndexes, EffectGraphSummaryHandle, EffectGraphSummaryLookupRecord, EffectGraphSummaryRecord,
};

pub(crate) fn build_effect_graph_summary_bundle_indexes(summaries: &[EffectGraphSummaryRecord]) -> EffectGraphSummaryBundleIndexes {
    let lookup_records = build_lookup_records(summaries);
    let (executable_spans, executable_effect_blocks) = build_executable_spans(summaries);

    EffectGraphSummaryBundleIndexes::new(lookup_records, executable_spans, executable_effect_blocks)
}

fn build_lookup_records(summaries: &[EffectGraphSummaryRecord]) -> Vec<EffectGraphSummaryLookupRecord> {
    let mut lookup_records = Vec::with_capacity(summaries.len());
    for (summary_index, summary) in summaries.iter().enumerate() {
        lookup_records.push(EffectGraphSummaryLookupRecord::new(
            summary.entry_address(),
            summary.end_address_exclusive(),
            summary.instruction_set(),
            EffectGraphSummaryHandle::new(summary_index as u32),
        ));
    }
    lookup_records.sort_by_key(|lookup_record| (lookup_record.instruction_set(), lookup_record.entry_address()));
    lookup_records
}

fn build_executable_spans(summaries: &[EffectGraphSummaryRecord]) -> (Vec<EffectGraphExecutableSpanRecord>, Vec<EffectGraphExecutableEffectBlockRecord>) {
    let mut executable_spans = Vec::with_capacity(summaries.len().saturating_mul(2));
    let mut executable_effect_blocks = Vec::new();
    for (summary_index, summary) in summaries.iter().copied().enumerate() {
        if !summary.is_straight_line_optimizable_candidate() {
            continue;
        }

        let summary_handle = EffectGraphSummaryHandle::new(summary_index as u32);
        let mut entry_span = EffectGraphExecutableSpanRecord::from_summary(summary_handle, summary);
        if let Some(effect_block_handle) = append_executable_effect_block_for_span(&mut executable_effect_blocks, entry_span) {
            entry_span = entry_span.with_executable_effect_block_handle(effect_block_handle);
        }
        executable_spans.push(entry_span);
        if let Some(memory_tail_span) = EffectGraphExecutableSpanRecord::from_summary_first_memory_effect(summary_handle, summary) {
            let mut memory_tail_span = memory_tail_span;
            if let Some(effect_block_handle) = append_executable_effect_block_for_span(&mut executable_effect_blocks, memory_tail_span) {
                memory_tail_span = memory_tail_span.with_executable_effect_block_handle(effect_block_handle);
            }
            executable_spans.push(memory_tail_span);
        }
    }

    (executable_spans, executable_effect_blocks)
}

fn append_executable_effect_block_for_span(
    executable_effect_blocks: &mut Vec<EffectGraphExecutableEffectBlockRecord>,
    span: EffectGraphExecutableSpanRecord,
) -> Option<EffectGraphExecutableEffectBlockHandle> {
    if !span_can_have_executable_effect_block(span) {
        return None;
    }

    let handle = EffectGraphExecutableEffectBlockHandle::new(u32::try_from(executable_effect_blocks.len()).ok()?);
    executable_effect_blocks.push(EffectGraphExecutableEffectBlockRecord::from_span(span));
    Some(handle)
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
