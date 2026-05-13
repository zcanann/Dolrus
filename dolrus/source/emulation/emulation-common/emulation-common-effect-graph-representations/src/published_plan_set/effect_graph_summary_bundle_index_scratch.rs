use crate::{
    EffectGraphExecutableEffectBlockHandle, EffectGraphExecutableEffectBlockRecord, EffectGraphExecutableSpanRecord, EffectGraphSummaryBundleIndexes,
    EffectGraphSummaryLookupRecord,
};
use common_types::ScratchVec;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphSummaryBundleIndexScratch {
    lookup_records: ScratchVec<EffectGraphSummaryLookupRecord>,
    executable_spans: ScratchVec<EffectGraphExecutableSpanRecord>,
    executable_effect_blocks: ScratchVec<EffectGraphExecutableEffectBlockRecord>,
}

impl EffectGraphSummaryBundleIndexScratch {
    pub fn reset_for_summary_count(
        &mut self,
        summary_count: usize,
    ) {
        self.lookup_records.reset_with_min_capacity(summary_count);
        self.executable_spans
            .reset_with_min_capacity(summary_count.saturating_mul(2));
        self.executable_effect_blocks
            .reset_with_min_capacity(summary_count);
    }

    pub(crate) fn push_lookup_record(
        &mut self,
        lookup_record: EffectGraphSummaryLookupRecord,
    ) {
        self.lookup_records.push(lookup_record);
    }

    pub(crate) fn sort_lookup_records(&mut self) {
        self.lookup_records
            .as_mut_slice()
            .sort_by_key(|lookup_record| (lookup_record.instruction_set(), lookup_record.entry_address()));
    }

    pub(crate) fn push_executable_span(
        &mut self,
        executable_span: EffectGraphExecutableSpanRecord,
    ) {
        self.executable_spans.push(executable_span);
    }

    pub(crate) fn push_executable_effect_block(
        &mut self,
        executable_effect_block: EffectGraphExecutableEffectBlockRecord,
    ) -> Option<EffectGraphExecutableEffectBlockHandle> {
        let handle = EffectGraphExecutableEffectBlockHandle::new(u32::try_from(self.executable_effect_blocks.len()).ok()?);
        self.executable_effect_blocks.push(executable_effect_block);
        Some(handle)
    }

    pub(crate) fn freeze_indexes(&self) -> EffectGraphSummaryBundleIndexes {
        EffectGraphSummaryBundleIndexes::new(
            self.lookup_records.as_slice().to_vec(),
            self.executable_spans.as_slice().to_vec(),
            self.executable_effect_blocks.as_slice().to_vec(),
        )
    }
}
