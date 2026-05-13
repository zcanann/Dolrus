use crate::{
    EffectGraphExecutableEffectBlockRecord, EffectGraphExecutableSpanRecord, EffectGraphSummaryBundleIndexScratch, EffectGraphSummaryLookupRecord,
    EffectGraphSummaryRecord,
};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphSummaryBundleIndexes {
    lookup_records: Vec<EffectGraphSummaryLookupRecord>,
    executable_spans: Vec<EffectGraphExecutableSpanRecord>,
    executable_effect_blocks: Vec<EffectGraphExecutableEffectBlockRecord>,
}

impl EffectGraphSummaryBundleIndexes {
    pub const fn new(
        lookup_records: Vec<EffectGraphSummaryLookupRecord>,
        executable_spans: Vec<EffectGraphExecutableSpanRecord>,
        executable_effect_blocks: Vec<EffectGraphExecutableEffectBlockRecord>,
    ) -> Self {
        Self {
            lookup_records,
            executable_spans,
            executable_effect_blocks,
        }
    }

    pub fn from_summaries(summaries: &[EffectGraphSummaryRecord]) -> Self {
        crate::published_plan_set::effect_graph_summary_bundle_index_builder::build_effect_graph_summary_bundle_indexes(summaries)
    }

    pub fn from_summaries_with_scratch(
        summaries: &[EffectGraphSummaryRecord],
        scratch: &mut EffectGraphSummaryBundleIndexScratch,
    ) -> Self {
        crate::published_plan_set::effect_graph_summary_bundle_index_builder::build_effect_graph_summary_bundle_indexes_with_scratch(summaries, scratch)
    }

    pub fn lookup_records(&self) -> &[EffectGraphSummaryLookupRecord] {
        &self.lookup_records
    }

    pub fn executable_spans(&self) -> &[EffectGraphExecutableSpanRecord] {
        &self.executable_spans
    }

    pub fn executable_effect_blocks(&self) -> &[EffectGraphExecutableEffectBlockRecord] {
        &self.executable_effect_blocks
    }

    pub(crate) fn lookup_records_storage(&self) -> &[EffectGraphSummaryLookupRecord] {
        &self.lookup_records
    }

    pub(crate) fn executable_effect_blocks_storage(&self) -> &[EffectGraphExecutableEffectBlockRecord] {
        &self.executable_effect_blocks
    }
}
