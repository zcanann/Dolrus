use crate::runtime_gba_effect_graph_startup_analysis::{
    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, RuntimeGbaEffectGraphStartupAnalysis, build_runtime_gba_effect_graph_seeded_startup_analysis_from_seed_addresses,
    build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses,
};
use crate::runtime_gba_effect_graph_summary_publication::RuntimeGbaEffectGraphStartupSummarySource;
use crate::runtime_gba_linked_session_diagnostics::{RuntimeGbaEffectGraphStartupSummarySample, RuntimeGbaEffectGraphStartupSummaryShapeSample};
use emulation_common_effect_graph_representations::EffectInstructionSet;

const HOT_OPTIMIZABLE_SUMMARY_SHAPE_SEED_MAX_INSTRUCTION_COUNT: u32 = 12;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphSeedAddresses {
    arm_seed_block_start_addresses: Vec<u64>,
    thumb_seed_block_start_addresses: Vec<u64>,
    ignored_sample_count: u64,
    seeded_sample_count: u64,
}

impl RuntimeGbaEffectGraphSeedAddresses {
    pub fn from_startup_summary_samples(
        samples: &[RuntimeGbaEffectGraphStartupSummarySample],
        audited_byte_count: usize,
    ) -> Self {
        Self::from_startup_summary_samples_and_shape_samples(samples, &[], audited_byte_count)
    }

    pub fn from_startup_summary_samples_and_shape_samples(
        samples: &[RuntimeGbaEffectGraphStartupSummarySample],
        shape_samples: &[RuntimeGbaEffectGraphStartupSummaryShapeSample],
        audited_byte_count: usize,
    ) -> Self {
        Self::from_startup_summary_sample_groups_and_shape_samples(&[samples], shape_samples, audited_byte_count)
    }

    pub fn from_startup_summary_sample_groups_and_shape_samples(
        sample_groups: &[&[RuntimeGbaEffectGraphStartupSummarySample]],
        shape_samples: &[RuntimeGbaEffectGraphStartupSummaryShapeSample],
        audited_byte_count: usize,
    ) -> Self {
        let audited_end_address = GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS.saturating_add(audited_byte_count as u64);
        let mut seed_addresses = Self::default();

        for samples in sample_groups {
            for sample in *samples {
                seed_addresses.add_seed_sample(
                    u64::from(sample.instruction_address()),
                    sample.instruction_set(),
                    sample.count(),
                    audited_end_address,
                );
            }
        }

        for shape_sample in shape_samples {
            if !startup_summary_shape_sample_is_refinement_seed_candidate(*shape_sample) {
                continue;
            }
            let summary_record = shape_sample.summary_record();
            seed_addresses.add_seed_sample(
                summary_record.entry_address(),
                summary_record.instruction_set(),
                shape_sample.count(),
                audited_end_address,
            );
        }

        seed_addresses.deduplicate_seed_addresses();
        seed_addresses
    }

    fn add_seed_sample(
        &mut self,
        instruction_address: u64,
        instruction_set: EffectInstructionSet,
        count: u64,
        audited_end_address: u64,
    ) {
        if instruction_address < GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS || instruction_address >= audited_end_address {
            self.ignored_sample_count = self.ignored_sample_count.saturating_add(count);
            return;
        }

        match instruction_set {
            EffectInstructionSet::ARM7TDMI_ARM => {
                self.arm_seed_block_start_addresses.push(instruction_address);
                self.seeded_sample_count = self.seeded_sample_count.saturating_add(count);
            }
            EffectInstructionSet::ARM7TDMI_THUMB => {
                self.thumb_seed_block_start_addresses.push(instruction_address);
                self.seeded_sample_count = self.seeded_sample_count.saturating_add(count);
            }
            _ => {
                self.ignored_sample_count = self.ignored_sample_count.saturating_add(count);
            }
        }
    }

    fn deduplicate_seed_addresses(&mut self) {
        self.arm_seed_block_start_addresses.sort_unstable();
        self.arm_seed_block_start_addresses.dedup();
        self.thumb_seed_block_start_addresses.sort_unstable();
        self.thumb_seed_block_start_addresses.dedup();
    }

    pub fn arm_seed_block_start_addresses(&self) -> &[u64] {
        &self.arm_seed_block_start_addresses
    }

    pub fn thumb_seed_block_start_addresses(&self) -> &[u64] {
        &self.thumb_seed_block_start_addresses
    }

    pub const fn ignored_sample_count(&self) -> u64 {
        self.ignored_sample_count
    }

    pub const fn seeded_sample_count(&self) -> u64 {
        self.seeded_sample_count
    }

    pub const fn unique_seed_address_count(&self) -> usize {
        self.arm_seed_block_start_addresses
            .len()
            .saturating_add(self.thumb_seed_block_start_addresses.len())
    }
}

fn startup_summary_shape_sample_is_refinement_seed_candidate(sample: RuntimeGbaEffectGraphStartupSummaryShapeSample) -> bool {
    let summary_record = sample.summary_record();
    matches!(sample.source(), RuntimeGbaEffectGraphStartupSummarySource::Baseline)
        && summary_record.is_straight_line_optimizable_candidate()
        && summary_record.instruction_count() <= HOT_OPTIMIZABLE_SUMMARY_SHAPE_SEED_MAX_INSTRUCTION_COUNT
}

#[derive(Debug)]
pub struct RuntimeGbaEffectGraphRefinedStartupAnalysis {
    seed_addresses: RuntimeGbaEffectGraphSeedAddresses,
    startup_analysis: RuntimeGbaEffectGraphStartupAnalysis,
}

impl RuntimeGbaEffectGraphRefinedStartupAnalysis {
    pub const fn seed_addresses(&self) -> &RuntimeGbaEffectGraphSeedAddresses {
        &self.seed_addresses
    }

    pub const fn startup_analysis(&self) -> &RuntimeGbaEffectGraphStartupAnalysis {
        &self.startup_analysis
    }

    pub fn into_startup_analysis(self) -> RuntimeGbaEffectGraphStartupAnalysis {
        self.startup_analysis
    }

    pub fn project_startup_summary_samples(
        &self,
        samples: &[RuntimeGbaEffectGraphStartupSummarySample],
    ) -> RuntimeGbaEffectGraphRefinementProjection {
        RuntimeGbaEffectGraphRefinementProjection::from_analysis_and_samples(&self.startup_analysis, &self.seed_addresses, samples)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphRefinementProjection {
    unique_seed_address_count: usize,
    seeded_sample_count: u64,
    ignored_sample_count: u64,
    projected_sample_count: u64,
    projected_hit_sample_count: u64,
    projected_miss_sample_count: u64,
}

impl RuntimeGbaEffectGraphRefinementProjection {
    pub(crate) fn from_analysis_and_samples(
        analysis: &RuntimeGbaEffectGraphStartupAnalysis,
        seed_addresses: &RuntimeGbaEffectGraphSeedAddresses,
        samples: &[RuntimeGbaEffectGraphStartupSummarySample],
    ) -> Self {
        Self::from_summary_lookup_and_samples(seed_addresses, samples, |instruction_address, instruction_set| {
            analysis
                .summary_containing_address(u64::from(instruction_address), instruction_set)
                .is_some()
        })
    }

    pub(crate) fn from_summary_lookup_and_samples(
        seed_addresses: &RuntimeGbaEffectGraphSeedAddresses,
        samples: &[RuntimeGbaEffectGraphStartupSummarySample],
        mut summary_containing_address: impl FnMut(u32, EffectInstructionSet) -> bool,
    ) -> Self {
        let mut projection = Self {
            unique_seed_address_count: seed_addresses.unique_seed_address_count(),
            seeded_sample_count: seed_addresses.seeded_sample_count(),
            ignored_sample_count: seed_addresses.ignored_sample_count(),
            ..Self::default()
        };

        for sample in samples {
            projection.projected_sample_count = projection.projected_sample_count.saturating_add(sample.count());
            if summary_containing_address(sample.instruction_address(), sample.instruction_set()) {
                projection.projected_hit_sample_count = projection
                    .projected_hit_sample_count
                    .saturating_add(sample.count());
            } else {
                projection.projected_miss_sample_count = projection
                    .projected_miss_sample_count
                    .saturating_add(sample.count());
            }
        }

        projection
    }

    pub const fn unique_seed_address_count(self) -> usize {
        self.unique_seed_address_count
    }

    pub const fn seeded_sample_count(self) -> u64 {
        self.seeded_sample_count
    }

    pub const fn ignored_sample_count(self) -> u64 {
        self.ignored_sample_count
    }

    pub const fn projected_sample_count(self) -> u64 {
        self.projected_sample_count
    }

    pub const fn projected_hit_sample_count(self) -> u64 {
        self.projected_hit_sample_count
    }

    pub const fn projected_miss_sample_count(self) -> u64 {
        self.projected_miss_sample_count
    }
}

pub fn build_runtime_gba_effect_graph_refined_startup_analysis_from_samples(
    rom_bytes: &[u8],
    max_byte_count: Option<usize>,
    samples: &[RuntimeGbaEffectGraphStartupSummarySample],
) -> RuntimeGbaEffectGraphRefinedStartupAnalysis {
    build_runtime_gba_effect_graph_refined_startup_analysis_from_samples_and_shapes(rom_bytes, max_byte_count, samples, &[])
}

pub fn build_runtime_gba_effect_graph_refined_startup_analysis_from_samples_and_shapes(
    rom_bytes: &[u8],
    max_byte_count: Option<usize>,
    samples: &[RuntimeGbaEffectGraphStartupSummarySample],
    shape_samples: &[RuntimeGbaEffectGraphStartupSummaryShapeSample],
) -> RuntimeGbaEffectGraphRefinedStartupAnalysis {
    let audited_byte_count = max_byte_count.unwrap_or(rom_bytes.len()).min(rom_bytes.len());
    let seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples_and_shape_samples(samples, shape_samples, audited_byte_count);
    let startup_analysis = build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
        rom_bytes,
        max_byte_count,
        seed_addresses.arm_seed_block_start_addresses(),
        seed_addresses.thumb_seed_block_start_addresses(),
    );

    RuntimeGbaEffectGraphRefinedStartupAnalysis {
        seed_addresses,
        startup_analysis,
    }
}

pub fn build_runtime_gba_effect_graph_seeded_refined_startup_analysis_from_samples(
    rom_bytes: &[u8],
    max_byte_count: Option<usize>,
    samples: &[RuntimeGbaEffectGraphStartupSummarySample],
) -> RuntimeGbaEffectGraphRefinedStartupAnalysis {
    let audited_byte_count = max_byte_count.unwrap_or(rom_bytes.len()).min(rom_bytes.len());
    let seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples(samples, audited_byte_count);
    build_runtime_gba_effect_graph_seeded_refined_startup_analysis_from_seed_addresses(rom_bytes, max_byte_count, seed_addresses)
}

pub(crate) fn build_runtime_gba_effect_graph_seeded_refined_startup_analysis_from_seed_addresses(
    rom_bytes: &[u8],
    max_byte_count: Option<usize>,
    seed_addresses: RuntimeGbaEffectGraphSeedAddresses,
) -> RuntimeGbaEffectGraphRefinedStartupAnalysis {
    let startup_analysis = build_runtime_gba_effect_graph_seeded_startup_analysis_from_seed_addresses(
        rom_bytes,
        max_byte_count,
        seed_addresses.arm_seed_block_start_addresses(),
        seed_addresses.thumb_seed_block_start_addresses(),
    );

    RuntimeGbaEffectGraphRefinedStartupAnalysis {
        seed_addresses,
        startup_analysis,
    }
}

#[cfg(test)]
mod tests {
    use super::{RuntimeGbaEffectGraphSeedAddresses, build_runtime_gba_effect_graph_refined_startup_analysis_from_samples};
    use crate::runtime_gba_effect_graph_startup_analysis::{GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, build_runtime_gba_effect_graph_startup_analysis};
    use crate::runtime_gba_effect_graph_summary_publication::RuntimeGbaEffectGraphStartupSummarySource;
    use crate::runtime_gba_linked_session_diagnostics::{RuntimeGbaEffectGraphStartupSummarySample, RuntimeGbaEffectGraphStartupSummaryShapeSample};
    use emulation_common_effect_graph_representations::{EffectGraphDependencyRange, EffectGraphSummaryRecord, EffectGraphSummaryStatus, EffectInstructionSet};

    #[test]
    fn seed_addresses_filter_to_known_rom_instruction_sets() {
        let samples = [
            RuntimeGbaEffectGraphStartupSummarySample::new_for_test(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2, EffectInstructionSet::ARM7TDMI_THUMB, 7),
            RuntimeGbaEffectGraphStartupSummarySample::new_for_test(0x0000_01A0, EffectInstructionSet::ARM7TDMI_ARM, 5),
            RuntimeGbaEffectGraphStartupSummarySample::new_for_test(0x0300_1000, EffectInstructionSet::ARM7TDMI_ARM, 3),
        ];

        let seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples(&samples, 16);

        assert_eq!(seed_addresses.thumb_seed_block_start_addresses(), &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2]);
        assert_eq!(seed_addresses.arm_seed_block_start_addresses(), &[]);
        assert_eq!(seed_addresses.seeded_sample_count(), 7);
        assert_eq!(seed_addresses.ignored_sample_count(), 8);
    }

    #[test]
    fn seed_addresses_include_hot_optimizable_baseline_summary_shapes() {
        let miss_samples = [RuntimeGbaEffectGraphStartupSummarySample::new_for_test(
            GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2,
            EffectInstructionSet::ARM7TDMI_THUMB,
            7,
        )];
        let shape_samples = [
            RuntimeGbaEffectGraphStartupSummaryShapeSample::new_for_test(
                RuntimeGbaEffectGraphStartupSummarySource::Baseline,
                summary_record_for_test(
                    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4,
                    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 8,
                    EffectInstructionSet::ARM7TDMI_THUMB,
                    2,
                    true,
                ),
                200,
            ),
            RuntimeGbaEffectGraphStartupSummaryShapeSample::new_for_test(
                RuntimeGbaEffectGraphStartupSummarySource::Baseline,
                summary_record_for_test(
                    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 8,
                    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 14,
                    EffectInstructionSet::ARM7TDMI_THUMB,
                    3,
                    true,
                ),
                300,
            ),
            RuntimeGbaEffectGraphStartupSummaryShapeSample::new_for_test(
                RuntimeGbaEffectGraphStartupSummarySource::Baseline,
                summary_record_for_test(
                    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 12,
                    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 34,
                    EffectInstructionSet::ARM7TDMI_THUMB,
                    11,
                    true,
                ),
                600,
            ),
            RuntimeGbaEffectGraphStartupSummaryShapeSample::new_for_test(
                RuntimeGbaEffectGraphStartupSummarySource::Refined,
                summary_record_for_test(
                    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 36,
                    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 38,
                    EffectInstructionSet::ARM7TDMI_THUMB,
                    2,
                    true,
                ),
                400,
            ),
            RuntimeGbaEffectGraphStartupSummaryShapeSample::new_for_test(
                RuntimeGbaEffectGraphStartupSummarySource::Baseline,
                summary_record_for_test(
                    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 40,
                    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 42,
                    EffectInstructionSet::ARM7TDMI_THUMB,
                    1,
                    false,
                ),
                100,
            ),
            RuntimeGbaEffectGraphStartupSummaryShapeSample::new_for_test(
                RuntimeGbaEffectGraphStartupSummarySource::Baseline,
                summary_record_for_test(0x0300_1000, 0x0300_1004, EffectInstructionSet::ARM7TDMI_ARM, 1, true),
                500,
            ),
        ];

        let seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples_and_shape_samples(&miss_samples, &shape_samples, 64);

        assert_eq!(
            seed_addresses.thumb_seed_block_start_addresses(),
            &[
                GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2,
                GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4,
                GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 8,
                GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 12
            ]
        );
        assert_eq!(seed_addresses.arm_seed_block_start_addresses(), &[]);
        assert_eq!(seed_addresses.seeded_sample_count(), 1107);
        assert_eq!(seed_addresses.ignored_sample_count(), 500);
    }

    #[test]
    fn seed_addresses_combine_miss_and_hot_hit_sample_groups() {
        let miss_samples = [RuntimeGbaEffectGraphStartupSummarySample::new_for_test(
            GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2,
            EffectInstructionSet::ARM7TDMI_THUMB,
            7,
        )];
        let hit_samples = [
            RuntimeGbaEffectGraphStartupSummarySample::new_for_test(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 4, EffectInstructionSet::ARM7TDMI_THUMB, 11),
            RuntimeGbaEffectGraphStartupSummarySample::new_for_test(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2, EffectInstructionSet::ARM7TDMI_THUMB, 13),
        ];

        let seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_sample_groups_and_shape_samples(&[&miss_samples, &hit_samples], &[], 16);

        assert_eq!(
            seed_addresses.thumb_seed_block_start_addresses(),
            &[
                GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2,
                GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4
            ]
        );
        assert_eq!(seed_addresses.arm_seed_block_start_addresses(), &[]);
        assert_eq!(seed_addresses.seeded_sample_count(), 31);
        assert_eq!(seed_addresses.ignored_sample_count(), 0);
    }

    #[test]
    fn refined_analysis_makes_observed_rom_miss_lookupable() {
        let rom_bytes = vec![0u8; 16];
        let samples = [RuntimeGbaEffectGraphStartupSummarySample::new_for_test(
            GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2,
            EffectInstructionSet::ARM7TDMI_THUMB,
            1,
        )];

        let baseline_analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, None);
        let refined_analysis = build_runtime_gba_effect_graph_refined_startup_analysis_from_samples(&rom_bytes, None, &samples);

        assert!(
            baseline_analysis
                .summary_for_entry(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2, EffectInstructionSet::ARM7TDMI_THUMB)
                .is_none()
        );
        assert!(
            refined_analysis
                .startup_analysis()
                .summary_for_entry(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2, EffectInstructionSet::ARM7TDMI_THUMB)
                .is_some()
        );
        assert_eq!(refined_analysis.seed_addresses().unique_seed_address_count(), 1);
        let projection = refined_analysis.project_startup_summary_samples(&samples);

        assert_eq!(projection.projected_sample_count(), 1);
        assert_eq!(projection.projected_hit_sample_count(), 1);
        assert_eq!(projection.projected_miss_sample_count(), 0);
    }

    const fn summary_record_for_test(
        entry_address: u64,
        end_address_exclusive: u64,
        instruction_set: EffectInstructionSet,
        instruction_count: u32,
        is_straight_line_optimizable_candidate: bool,
    ) -> EffectGraphSummaryRecord {
        EffectGraphSummaryRecord::new(
            entry_address,
            end_address_exclusive,
            instruction_set,
            instruction_count,
            false,
            None,
            is_straight_line_optimizable_candidate,
            0,
            EffectGraphSummaryStatus::Valid,
            EffectGraphDependencyRange::new(0, 0),
        )
    }
}
