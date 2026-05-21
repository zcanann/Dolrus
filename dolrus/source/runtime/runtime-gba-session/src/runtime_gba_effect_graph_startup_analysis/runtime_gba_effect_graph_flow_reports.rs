use super::RuntimeGbaEffectGraphStartupBuildScratch;
use super::runtime_gba_effect_graph_analysis_stats::saturating_nanoseconds;
use super::runtime_gba_effect_graph_startup_instruction_facts::collect_parallel_instruction_fact_sets_into_scratch;
use emulation_common_effect_graph_pipeline::{EffectGraphBuildReport, build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch};
use emulation_common_effect_graph_representations::EffectGraphExecutableRegion;
use std::time::Instant;

pub(super) struct RuntimeGbaEffectGraphAuditReportBuildOutput {
    arm_report: EffectGraphBuildReport,
    thumb_report: EffectGraphBuildReport,
    range_elapsed_nanoseconds: u64,
    instruction_fact_elapsed_nanoseconds: u64,
    flow_graph_elapsed_nanoseconds: u64,
}

impl RuntimeGbaEffectGraphAuditReportBuildOutput {
    pub(super) const fn range_elapsed_nanoseconds(&self) -> u64 {
        self.range_elapsed_nanoseconds
    }

    pub(super) const fn instruction_fact_elapsed_nanoseconds(&self) -> u64 {
        self.instruction_fact_elapsed_nanoseconds
    }

    pub(super) const fn flow_graph_elapsed_nanoseconds(&self) -> u64 {
        self.flow_graph_elapsed_nanoseconds
    }

    pub(super) fn into_reports(self) -> (EffectGraphBuildReport, EffectGraphBuildReport) {
        (self.arm_report, self.thumb_report)
    }
}

pub(super) fn build_linear_audit_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_seed_block_start_addresses: &[u64],
    thumb_seed_block_start_addresses: &[u64],
    build_scratch: &mut RuntimeGbaEffectGraphStartupBuildScratch,
) -> RuntimeGbaEffectGraphAuditReportBuildOutput {
    let range_started_at = Instant::now();
    build_scratch.ranges.reset_linear(rom_region);
    let range_elapsed_nanoseconds = saturating_nanoseconds(range_started_at.elapsed());
    let instruction_fact_started_at = Instant::now();
    collect_parallel_instruction_fact_sets_into_scratch(rom_region, &build_scratch.ranges, false, &mut build_scratch.instruction_facts);
    let instruction_fact_elapsed_nanoseconds = saturating_nanoseconds(instruction_fact_started_at.elapsed());
    let flow_graph_started_at = Instant::now();
    let arm_instruction_facts = &mut build_scratch.instruction_facts.arm_facts;
    let thumb_instruction_facts = &mut build_scratch.instruction_facts.thumb_facts;
    let arm_audit_scratch = &mut build_scratch.arm_audit;
    let thumb_audit_scratch = &mut build_scratch.thumb_audit;
    let (arm_report, thumb_report) = rayon::join(
        || {
            build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch(
                arm_instruction_facts,
                arm_seed_block_start_addresses,
                arm_audit_scratch,
            )
        },
        || {
            build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch(
                thumb_instruction_facts,
                thumb_seed_block_start_addresses,
                thumb_audit_scratch,
            )
        },
    );
    RuntimeGbaEffectGraphAuditReportBuildOutput {
        arm_report,
        thumb_report,
        range_elapsed_nanoseconds,
        instruction_fact_elapsed_nanoseconds,
        flow_graph_elapsed_nanoseconds: saturating_nanoseconds(flow_graph_started_at.elapsed()),
    }
}

pub(super) fn build_seeded_audit_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_seed_block_start_addresses: &[u64],
    thumb_seed_block_start_addresses: &[u64],
    build_scratch: &mut RuntimeGbaEffectGraphStartupBuildScratch,
) -> RuntimeGbaEffectGraphAuditReportBuildOutput {
    let range_started_at = Instant::now();
    build_scratch
        .ranges
        .reset_seeded(rom_region, arm_seed_block_start_addresses, thumb_seed_block_start_addresses);
    let range_elapsed_nanoseconds = saturating_nanoseconds(range_started_at.elapsed());
    let instruction_fact_started_at = Instant::now();
    collect_parallel_instruction_fact_sets_into_scratch(rom_region, &build_scratch.ranges, true, &mut build_scratch.instruction_facts);
    let instruction_fact_elapsed_nanoseconds = saturating_nanoseconds(instruction_fact_started_at.elapsed());
    let flow_graph_started_at = Instant::now();
    let arm_instruction_facts = &mut build_scratch.instruction_facts.arm_facts;
    let thumb_instruction_facts = &mut build_scratch.instruction_facts.thumb_facts;
    let arm_audit_scratch = &mut build_scratch.arm_audit;
    let thumb_audit_scratch = &mut build_scratch.thumb_audit;
    let (arm_report, thumb_report) = rayon::join(
        || {
            build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch(
                arm_instruction_facts,
                arm_seed_block_start_addresses,
                arm_audit_scratch,
            )
        },
        || {
            build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch(
                thumb_instruction_facts,
                thumb_seed_block_start_addresses,
                thumb_audit_scratch,
            )
        },
    );
    RuntimeGbaEffectGraphAuditReportBuildOutput {
        arm_report,
        thumb_report,
        range_elapsed_nanoseconds,
        instruction_fact_elapsed_nanoseconds,
        flow_graph_elapsed_nanoseconds: saturating_nanoseconds(flow_graph_started_at.elapsed()),
    }
}
