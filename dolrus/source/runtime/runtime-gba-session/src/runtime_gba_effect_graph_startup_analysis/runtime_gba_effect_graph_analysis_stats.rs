use super::GBA_EFFECT_GRAPH_ANALYSIS_RANGE_TARGET_BYTES;
use super::runtime_gba_effect_graph_startup_instruction_facts::{linear_instruction_range_count, seeded_instruction_range_count};
use emulation_common_effect_graph_representations::{EffectGraphExecutableRegion, EffectGraphExecutionSnapshot, EffectGraphPreparedSummaryBundle};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphBuildRangeStats {
    arm_range_count: usize,
    thumb_range_count: usize,
    arm_seeded_range_count: usize,
    thumb_seeded_range_count: usize,
    bytes_per_range: usize,
}

impl RuntimeGbaEffectGraphBuildRangeStats {
    pub(super) const fn new(
        arm_range_count: usize,
        thumb_range_count: usize,
        arm_seeded_range_count: usize,
        thumb_seeded_range_count: usize,
        bytes_per_range: usize,
    ) -> Self {
        Self {
            arm_range_count,
            thumb_range_count,
            arm_seeded_range_count,
            thumb_seeded_range_count,
            bytes_per_range,
        }
    }

    pub const fn arm_range_count(self) -> usize {
        self.arm_range_count
    }

    pub const fn thumb_range_count(self) -> usize {
        self.thumb_range_count
    }

    pub const fn arm_seeded_range_count(self) -> usize {
        self.arm_seeded_range_count
    }

    pub const fn thumb_seeded_range_count(self) -> usize {
        self.thumb_seeded_range_count
    }

    pub const fn bytes_per_range(self) -> usize {
        self.bytes_per_range
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphBuildPhaseStats {
    total_elapsed_nanoseconds: u64,
    range_elapsed_nanoseconds: u64,
    instruction_fact_elapsed_nanoseconds: u64,
    flow_graph_elapsed_nanoseconds: u64,
    audit_elapsed_nanoseconds: u64,
    summary_elapsed_nanoseconds: u64,
    import_elapsed_nanoseconds: u64,
}

impl RuntimeGbaEffectGraphBuildPhaseStats {
    pub(super) const fn new(
        total_elapsed_nanoseconds: u64,
        range_elapsed_nanoseconds: u64,
        instruction_fact_elapsed_nanoseconds: u64,
        flow_graph_elapsed_nanoseconds: u64,
        audit_elapsed_nanoseconds: u64,
        summary_elapsed_nanoseconds: u64,
        import_elapsed_nanoseconds: u64,
    ) -> Self {
        Self {
            total_elapsed_nanoseconds,
            range_elapsed_nanoseconds,
            instruction_fact_elapsed_nanoseconds,
            flow_graph_elapsed_nanoseconds,
            audit_elapsed_nanoseconds,
            summary_elapsed_nanoseconds,
            import_elapsed_nanoseconds,
        }
    }

    pub const fn total_elapsed_nanoseconds(self) -> u64 {
        self.total_elapsed_nanoseconds
    }

    pub const fn range_elapsed_nanoseconds(self) -> u64 {
        self.range_elapsed_nanoseconds
    }

    pub const fn instruction_fact_elapsed_nanoseconds(self) -> u64 {
        self.instruction_fact_elapsed_nanoseconds
    }

    pub const fn flow_graph_elapsed_nanoseconds(self) -> u64 {
        self.flow_graph_elapsed_nanoseconds
    }

    pub const fn audit_elapsed_nanoseconds(self) -> u64 {
        self.audit_elapsed_nanoseconds
    }

    pub const fn summary_elapsed_nanoseconds(self) -> u64 {
        self.summary_elapsed_nanoseconds
    }

    pub const fn import_elapsed_nanoseconds(self) -> u64 {
        self.import_elapsed_nanoseconds
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphBundleStats {
    generation: u64,
    summary_count: usize,
    dependency_count: usize,
    lookup_record_count: usize,
    executable_span_count: usize,
    executable_effect_block_count: usize,
    dense_memory_executor_contract_count: usize,
    bulk_memory_plan_count: usize,
    first_summary_usable: bool,
}

impl RuntimeGbaEffectGraphBundleStats {
    pub const fn generation(self) -> u64 {
        self.generation
    }

    pub const fn summary_count(self) -> usize {
        self.summary_count
    }

    pub const fn dependency_count(self) -> usize {
        self.dependency_count
    }

    pub const fn lookup_record_count(self) -> usize {
        self.lookup_record_count
    }

    pub const fn executable_span_count(self) -> usize {
        self.executable_span_count
    }

    pub const fn executable_effect_block_count(self) -> usize {
        self.executable_effect_block_count
    }

    pub const fn dense_memory_executor_contract_count(self) -> usize {
        self.dense_memory_executor_contract_count
    }

    pub const fn bulk_memory_plan_count(self) -> usize {
        self.bulk_memory_plan_count
    }

    pub const fn first_summary_usable(self) -> bool {
        self.first_summary_usable
    }
}

pub(super) fn bundle_stats(
    prepared_bundle: &EffectGraphPreparedSummaryBundle,
    execution_snapshot: &EffectGraphExecutionSnapshot<'_>,
) -> RuntimeGbaEffectGraphBundleStats {
    let bundle = prepared_bundle.summary_bundle();
    let first_summary_usable = bundle
        .summaries()
        .first()
        .is_some_and(|summary| bundle.summary_is_usable_for_entry(summary.entry_address(), summary.instruction_set(), execution_snapshot));

    RuntimeGbaEffectGraphBundleStats {
        generation: bundle.generation(),
        summary_count: bundle.summaries().len(),
        dependency_count: bundle.dependencies().len(),
        lookup_record_count: bundle.lookup_records().len(),
        executable_span_count: bundle.executable_spans().len(),
        executable_effect_block_count: bundle.executable_effect_blocks().len(),
        dense_memory_executor_contract_count: prepared_bundle
            .dense_memory_executor_contracts()
            .contract_count(),
        bulk_memory_plan_count: prepared_bundle.bulk_memory_plans().plan_count(),
        first_summary_usable,
    }
}

pub(in crate::runtime_gba_effect_graph_startup_analysis) fn saturating_nanoseconds(duration: Duration) -> u64 {
    duration.as_nanos().min(u128::from(u64::MAX)) as u64
}

pub(super) fn linear_build_range_stats(rom_region: EffectGraphExecutableRegion<'_>) -> RuntimeGbaEffectGraphBuildRangeStats {
    RuntimeGbaEffectGraphBuildRangeStats::new(
        linear_instruction_range_count(rom_region, 4),
        linear_instruction_range_count(rom_region, 2),
        0,
        0,
        GBA_EFFECT_GRAPH_ANALYSIS_RANGE_TARGET_BYTES,
    )
}

pub(super) fn seeded_build_range_stats(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_seed_block_start_addresses: &[u64],
    thumb_seed_block_start_addresses: &[u64],
) -> RuntimeGbaEffectGraphBuildRangeStats {
    RuntimeGbaEffectGraphBuildRangeStats::new(
        0,
        0,
        seeded_instruction_range_count(rom_region, arm_seed_block_start_addresses, 4),
        seeded_instruction_range_count(rom_region, thumb_seed_block_start_addresses, 2),
        GBA_EFFECT_GRAPH_ANALYSIS_RANGE_TARGET_BYTES,
    )
}
