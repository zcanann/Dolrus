use crate::RuntimeGbaEffectGraphStartupAnalysis;
use emulation_common_effect_graph::EffectInstructionSet;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Debug)]
pub struct RuntimeGbaEffectGraphStartupSummaryPublication {
    inner: Arc<RuntimeGbaEffectGraphStartupSummaryPublicationInner>,
}

#[derive(Debug)]
struct RuntimeGbaEffectGraphStartupSummaryPublicationInner {
    baseline_analysis: Arc<RuntimeGbaEffectGraphStartupAnalysis>,
    refined_analysis: OnceLock<Arc<RuntimeGbaEffectGraphStartupAnalysis>>,
}

impl RuntimeGbaEffectGraphStartupSummaryPublication {
    pub fn new(baseline_analysis: Arc<RuntimeGbaEffectGraphStartupAnalysis>) -> Self {
        Self {
            inner: Arc::new(RuntimeGbaEffectGraphStartupSummaryPublicationInner {
                baseline_analysis,
                refined_analysis: OnceLock::new(),
            }),
        }
    }

    pub fn current_analysis(&self) -> &RuntimeGbaEffectGraphStartupAnalysis {
        self.inner
            .refined_analysis
            .get()
            .map(Arc::as_ref)
            .unwrap_or(&self.inner.baseline_analysis)
    }

    pub fn publish_refined_analysis(
        &self,
        refined_analysis: RuntimeGbaEffectGraphStartupAnalysis,
    ) -> bool {
        self.inner
            .refined_analysis
            .set(Arc::new(refined_analysis))
            .is_ok()
    }

    pub fn refined_analysis_is_published(&self) -> bool {
        self.inner.refined_analysis.get().is_some()
    }

    pub fn summary_for_entry(
        &self,
        entry_address: u64,
        instruction_set: EffectInstructionSet,
    ) -> bool {
        self.current_analysis()
            .summary_for_entry(entry_address, instruction_set)
            .is_some()
    }

    pub fn summary_containing_address(
        &self,
        address: u64,
        instruction_set: EffectInstructionSet,
    ) -> bool {
        self.current_analysis()
            .summary_containing_address(address, instruction_set)
            .is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::RuntimeGbaEffectGraphStartupSummaryPublication;
    use crate::runtime_gba_effect_graph_startup_analysis::{
        GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, build_runtime_gba_effect_graph_startup_analysis, build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses,
    };
    use emulation_common_effect_graph::EffectInstructionSet;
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
    fn publication_keeps_the_first_refined_analysis() {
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
        assert!(
            !publication.publish_refined_analysis(build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
                &rom_bytes,
                None,
                &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4],
                &[],
            ))
        );
    }
}
