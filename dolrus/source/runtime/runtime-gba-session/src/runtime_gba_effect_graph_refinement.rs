use crate::runtime_gba_effect_graph_startup_analysis::{
    GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, RuntimeGbaEffectGraphStartupAnalysis, build_runtime_gba_effect_graph_seeded_startup_analysis_from_seed_addresses,
    build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses,
};
use crate::runtime_gba_linked_session_diagnostics::RuntimeGbaEffectGraphStartupSummarySample;
use emulation_common_effect_graph_representations::EffectInstructionSet;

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
        let audited_end_address = GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS.saturating_add(audited_byte_count as u64);
        let mut seed_addresses = Self::default();

        for sample in samples {
            let instruction_address = u64::from(sample.instruction_address());
            if instruction_address < GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS || instruction_address >= audited_end_address {
                seed_addresses.ignored_sample_count = seed_addresses
                    .ignored_sample_count
                    .saturating_add(sample.count());
                continue;
            }

            match sample.instruction_set() {
                EffectInstructionSet::ARM7TDMI_ARM => {
                    seed_addresses
                        .arm_seed_block_start_addresses
                        .push(instruction_address);
                    seed_addresses.seeded_sample_count = seed_addresses
                        .seeded_sample_count
                        .saturating_add(sample.count());
                }
                EffectInstructionSet::ARM7TDMI_THUMB => {
                    seed_addresses
                        .thumb_seed_block_start_addresses
                        .push(instruction_address);
                    seed_addresses.seeded_sample_count = seed_addresses
                        .seeded_sample_count
                        .saturating_add(sample.count());
                }
                _ => {
                    seed_addresses.ignored_sample_count = seed_addresses
                        .ignored_sample_count
                        .saturating_add(sample.count());
                }
            }
        }

        seed_addresses.arm_seed_block_start_addresses.sort_unstable();
        seed_addresses.arm_seed_block_start_addresses.dedup();
        seed_addresses.thumb_seed_block_start_addresses.sort_unstable();
        seed_addresses.thumb_seed_block_start_addresses.dedup();
        seed_addresses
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

#[derive(Clone, Debug)]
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
    let audited_byte_count = max_byte_count.unwrap_or(rom_bytes.len()).min(rom_bytes.len());
    let seed_addresses = RuntimeGbaEffectGraphSeedAddresses::from_startup_summary_samples(samples, audited_byte_count);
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
    use crate::runtime_gba_linked_session_diagnostics::RuntimeGbaEffectGraphStartupSummarySample;
    use emulation_common_effect_graph_representations::EffectInstructionSet;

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
}
