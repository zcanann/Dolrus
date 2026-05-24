use crate::{RuntimeGbaEffectGraphStartupAnalysis, RuntimeGbaEffectGraphSummaryHit};
use emulation_common_effect_graph_representations::EffectInstructionSet;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicUsize, Ordering},
};

// Live refined-analysis publication is an import barrier for every linked
// machine. Keep runtime refinement to one batched generation; broader growth
// belongs in startup/offline analysis so prepared execution stays stable.
const MAX_REFINED_STARTUP_ANALYSIS_PUBLICATION_COUNT: usize = 1;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RuntimeGbaEffectGraphStartupSummarySource {
    Baseline,
    Refined,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphStartupSummaryPublicationHit {
    source: RuntimeGbaEffectGraphStartupSummarySource,
    summary_hit: RuntimeGbaEffectGraphSummaryHit,
}

impl RuntimeGbaEffectGraphStartupSummaryPublicationHit {
    pub const fn source(self) -> RuntimeGbaEffectGraphStartupSummarySource {
        self.source
    }

    pub const fn summary_hit(self) -> RuntimeGbaEffectGraphSummaryHit {
        self.summary_hit
    }
}

#[derive(Clone, Debug)]
pub struct RuntimeGbaEffectGraphStartupSummaryPublication {
    inner: Arc<RuntimeGbaEffectGraphStartupSummaryPublicationInner>,
}

#[derive(Debug)]
struct RuntimeGbaEffectGraphStartupSummaryPublicationInner {
    baseline_analysis: Arc<RuntimeGbaEffectGraphStartupAnalysis>,
    refined_analyses: [OnceLock<Arc<RuntimeGbaEffectGraphStartupAnalysis>>; MAX_REFINED_STARTUP_ANALYSIS_PUBLICATION_COUNT],
    refined_analysis_count: AtomicUsize,
}

impl RuntimeGbaEffectGraphStartupSummaryPublication {
    pub fn new(baseline_analysis: Arc<RuntimeGbaEffectGraphStartupAnalysis>) -> Self {
        Self {
            inner: Arc::new(RuntimeGbaEffectGraphStartupSummaryPublicationInner {
                baseline_analysis,
                refined_analyses: std::array::from_fn(|_| OnceLock::new()),
                refined_analysis_count: AtomicUsize::new(0),
            }),
        }
    }

    pub fn current_analysis(&self) -> &RuntimeGbaEffectGraphStartupAnalysis {
        let refined_analysis_count = self.refined_analysis_count();
        if refined_analysis_count == 0 {
            return &self.inner.baseline_analysis;
        }

        self.inner.refined_analyses[refined_analysis_count - 1]
            .get()
            .map(Arc::as_ref)
            .unwrap_or(&self.inner.baseline_analysis)
    }

    pub fn baseline_analysis(&self) -> &RuntimeGbaEffectGraphStartupAnalysis {
        &self.inner.baseline_analysis
    }

    pub fn publish_refined_analysis(
        &self,
        refined_analysis: RuntimeGbaEffectGraphStartupAnalysis,
    ) -> bool {
        let refined_analysis_index = self.refined_analysis_count();
        if refined_analysis_index >= MAX_REFINED_STARTUP_ANALYSIS_PUBLICATION_COUNT {
            return false;
        }

        if self.inner.refined_analyses[refined_analysis_index]
            .set(Arc::new(refined_analysis))
            .is_err()
        {
            return false;
        }

        self.inner
            .refined_analysis_count
            .store(refined_analysis_index + 1, Ordering::Release);
        true
    }

    pub fn refined_analysis_is_published(&self) -> bool {
        self.refined_analysis_count() != 0
    }

    pub fn can_publish_refined_analysis(&self) -> bool {
        self.refined_analysis_count() < MAX_REFINED_STARTUP_ANALYSIS_PUBLICATION_COUNT
    }

    pub fn refined_analysis_count(&self) -> usize {
        self.inner.refined_analysis_count.load(Ordering::Acquire)
    }

    pub const fn refined_analysis_limit(&self) -> usize {
        MAX_REFINED_STARTUP_ANALYSIS_PUBLICATION_COUNT
    }

    pub fn summary_for_entry(
        &self,
        entry_address: u64,
        instruction_set: EffectInstructionSet,
    ) -> bool {
        self.any_analysis_has_summary_for_entry(entry_address, instruction_set)
    }

    pub fn summary_containing_address(
        &self,
        address: u64,
        instruction_set: EffectInstructionSet,
    ) -> bool {
        self.any_analysis_has_summary_containing_address(address, instruction_set)
    }

    pub fn summary_containing_address_source(
        &self,
        address: u64,
        instruction_set: EffectInstructionSet,
    ) -> Option<RuntimeGbaEffectGraphStartupSummarySource> {
        self.summary_containing_address_publication_hit(address, instruction_set)
            .map(RuntimeGbaEffectGraphStartupSummaryPublicationHit::source)
    }

    pub fn summary_containing_address_publication_hit(
        &self,
        address: u64,
        instruction_set: EffectInstructionSet,
    ) -> Option<RuntimeGbaEffectGraphStartupSummaryPublicationHit> {
        let baseline_hit = self
            .inner
            .baseline_analysis
            .summary_containing_address(address, instruction_set)
            .map(|summary_hit| RuntimeGbaEffectGraphStartupSummaryPublicationHit {
                source: RuntimeGbaEffectGraphStartupSummarySource::Baseline,
                summary_hit,
            });

        for refined_analysis_index in (0..self.refined_analysis_count()).rev() {
            if let Some(summary_hit) = self.inner.refined_analyses[refined_analysis_index]
                .get()
                .and_then(|analysis| analysis.summary_containing_address(address, instruction_set))
            {
                let refined_hit = RuntimeGbaEffectGraphStartupSummaryPublicationHit {
                    source: RuntimeGbaEffectGraphStartupSummarySource::Refined,
                    summary_hit,
                };
                if let Some(baseline_hit) = baseline_hit {
                    if baseline_hit.should_prefer_over_refined(refined_hit) {
                        return Some(baseline_hit);
                    }
                }
                return Some(refined_hit);
            }
        }

        baseline_hit
    }

    fn any_analysis_has_summary_for_entry(
        &self,
        entry_address: u64,
        instruction_set: EffectInstructionSet,
    ) -> bool {
        for refined_analysis_index in (0..self.refined_analysis_count()).rev() {
            if self.inner.refined_analyses[refined_analysis_index]
                .get()
                .is_some_and(|analysis| {
                    analysis
                        .summary_for_entry(entry_address, instruction_set)
                        .is_some()
                })
            {
                return true;
            }
        }

        self.inner
            .baseline_analysis
            .summary_for_entry(entry_address, instruction_set)
            .is_some()
    }

    fn any_analysis_has_summary_containing_address(
        &self,
        address: u64,
        instruction_set: EffectInstructionSet,
    ) -> bool {
        for refined_analysis_index in (0..self.refined_analysis_count()).rev() {
            if self.inner.refined_analyses[refined_analysis_index]
                .get()
                .is_some_and(|analysis| {
                    analysis
                        .summary_containing_address(address, instruction_set)
                        .is_some()
                })
            {
                return true;
            }
        }

        self.inner
            .baseline_analysis
            .summary_containing_address(address, instruction_set)
            .is_some()
    }
}

impl RuntimeGbaEffectGraphStartupSummaryPublicationHit {
    const fn should_prefer_over_refined(
        self,
        refined_hit: Self,
    ) -> bool {
        self.summary_hit.is_straight_line_optimizable_candidate() && !refined_hit.summary_hit.is_straight_line_optimizable_candidate()
    }
}

#[cfg(test)]
mod tests {
    use super::{RuntimeGbaEffectGraphStartupSummaryPublication, RuntimeGbaEffectGraphStartupSummarySource};
    use crate::runtime_gba_effect_graph_startup_analysis::{
        GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, build_runtime_gba_effect_graph_startup_analysis, build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses,
    };
    use emulation_common_effect_graph_representations::EffectInstructionSet;
    use std::sync::Arc;

    #[test]
    fn publication_reads_baseline_until_refined_analysis_is_published() {
        let rom_bytes = vec![0u8; 16];
        let publication = RuntimeGbaEffectGraphStartupSummaryPublication::new(Arc::new(build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, None)));

        assert!(!publication.refined_analysis_is_published());
        assert!(!publication.summary_for_entry(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2, EffectInstructionSet::ARM7TDMI_THUMB,));

        let refined_analysis =
            build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(&rom_bytes, None, &[], &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2]);

        assert!(publication.publish_refined_analysis(refined_analysis));
        assert!(publication.refined_analysis_is_published());
        assert!(publication.summary_for_entry(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2, EffectInstructionSet::ARM7TDMI_THUMB,));
    }

    #[test]
    fn publication_allows_one_live_refined_analysis() {
        let rom_bytes = vec![0u8; 16];
        let publication = RuntimeGbaEffectGraphStartupSummaryPublication::new(Arc::new(build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, None)));

        assert!(
            publication.publish_refined_analysis(build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
                &rom_bytes,
                None,
                &[],
                &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2],
            ))
        );
        assert!(!publication.can_publish_refined_analysis());
        assert!(
            !publication.publish_refined_analysis(build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
                &rom_bytes,
                None,
                &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4],
                &[],
            ))
        );
        assert_eq!(publication.refined_analysis_count(), 1);
        assert!(publication.summary_for_entry(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2, EffectInstructionSet::ARM7TDMI_THUMB,));
        assert!(!publication.summary_for_entry(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4, EffectInstructionSet::ARM7TDMI_ARM,));
    }

    #[test]
    fn publication_prefers_baseline_executable_summary_over_refined_non_executable_shadow() {
        let mut rom_bytes = vec![0u8; 6];
        rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x1C00u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xE7FEu16.to_le_bytes());
        let address = GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2;
        let baseline_analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let baseline_hit = baseline_analysis
            .summary_containing_address(address, EffectInstructionSet::ARM7TDMI_THUMB)
            .expect("expected baseline summary for Thumb address");
        assert!(baseline_hit.is_straight_line_optimizable_candidate());
        let publication = RuntimeGbaEffectGraphStartupSummaryPublication::new(Arc::new(baseline_analysis));

        let refined_analysis = build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(&rom_bytes, Some(rom_bytes.len()), &[], &[address]);
        let refined_hit = refined_analysis
            .summary_containing_address(address, EffectInstructionSet::ARM7TDMI_THUMB)
            .expect("expected refined summary for seeded Thumb address");
        assert!(!refined_hit.is_straight_line_optimizable_candidate());

        assert!(publication.publish_refined_analysis(refined_analysis));
        let publication_hit = publication
            .summary_containing_address_publication_hit(address, EffectInstructionSet::ARM7TDMI_THUMB)
            .expect("expected published summary for seeded Thumb address");

        assert_eq!(publication_hit.source(), RuntimeGbaEffectGraphStartupSummarySource::Baseline);
        assert!(
            publication_hit
                .summary_hit()
                .is_straight_line_optimizable_candidate()
        );
    }
}
