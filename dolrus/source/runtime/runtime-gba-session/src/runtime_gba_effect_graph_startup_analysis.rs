use emulation_common_effect_graph_pipeline::{EffectGraphAuditBuildScratch, EffectGraphPipelinePartitioning};
use emulation_common_effect_graph_representations::{
    EffectGraphAuditSummary, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphExecutionSnapshot, EffectGraphNormalizedRegion,
    EffectGraphPreparedSummaryBundle, EffectGraphSummaryBundle, EffectGraphSummaryHandle, EffectGraphSummaryRecord, EffectInstructionSet,
};
use emulation_gba_machine::{
    GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedControlEntryImport,
    GbaMachineArm7tdmiPreparedRegisterEntryImport,
};
use std::time::Instant;

mod runtime_gba_arm7tdmi_instruction_classification;
mod runtime_gba_effect_graph_analysis_stats;
mod runtime_gba_effect_graph_bulk_memory_plan_import_batches;
mod runtime_gba_effect_graph_flow_reports;
mod runtime_gba_effect_graph_prepared_import_batches;
mod runtime_gba_effect_graph_prepared_publication_imports;
mod runtime_gba_effect_graph_startup_instruction_facts;
mod runtime_gba_effect_graph_summary_bundles;
mod runtime_gba_ordered_optional_outputs;

#[cfg(test)]
use runtime_gba_arm7tdmi_instruction_classification::{classify_arm_instruction, classify_thumb_instruction};
use runtime_gba_arm7tdmi_instruction_classification::{classify_arm_instruction_from_bytes, classify_thumb_instruction_from_bytes};
pub use runtime_gba_effect_graph_analysis_stats::{
    RuntimeGbaEffectGraphBuildPhaseStats, RuntimeGbaEffectGraphBuildRangeStats, RuntimeGbaEffectGraphBundleStats,
};
use runtime_gba_effect_graph_analysis_stats::{bundle_stats, linear_build_range_stats, saturating_nanoseconds, seeded_build_range_stats};
use runtime_gba_effect_graph_bulk_memory_plan_import_batches::{
    RuntimeGbaEffectGraphBulkMemoryPlanImportBatches, effect_graph_bulk_memory_plan_imports_from_prepared_bundles,
};
use runtime_gba_effect_graph_flow_reports::{build_linear_audit_reports, build_seeded_audit_reports};
pub use runtime_gba_effect_graph_prepared_import_batches::{
    RuntimeGbaEffectGraphPreparedEntryImportBatch, RuntimeGbaEffectGraphPreparedEntryImportBatches, RuntimeGbaEffectGraphPreparedPackageStats,
};
use runtime_gba_effect_graph_prepared_import_batches::{static_prepared_entry_imports_from_reports, static_seeded_prepared_entry_imports_from_reports};
pub(crate) use runtime_gba_effect_graph_prepared_publication_imports::{
    RuntimeGbaEffectGraphPreparedPublicationImportView, RuntimeGbaEffectGraphPreparedPublicationImports, RuntimeGbaEffectGraphStartupPreparedPublicationImports,
};
use runtime_gba_effect_graph_startup_instruction_facts::{RuntimeGbaEffectGraphAnalysisRangeScratch, RuntimeGbaEffectGraphInstructionFactScratch};
use runtime_gba_effect_graph_summary_bundles::build_summary_bundles;
pub(in crate::runtime_gba_effect_graph_startup_analysis) use runtime_gba_ordered_optional_outputs::ordered_survivor_outputs_from_optional_outputs;

pub const GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS: u64 = 0x0800_0000;
const GBA_EFFECT_GRAPH_ROM_REGION_GENERATION: u64 = 0;
const GBA_EFFECT_GRAPH_STARTUP_BUNDLE_GENERATION: u64 = 1;
const GBA_EFFECT_GRAPH_REFINED_BUNDLE_GENERATION: u64 = 2;
const GBA_EFFECT_GRAPH_REFINEMENT_MAX_INSTRUCTIONS_PER_SEED: usize = 64;
const GBA_EFFECT_GRAPH_ANALYSIS_RANGE_TARGET_BYTES: usize = 16 * 1024;
const GBA_EFFECT_GRAPH_SUMMARY_RANGE_TARGET_BLOCKS: usize = 1024;
const GBA_EFFECT_GRAPH_IMPORT_RANGE_TARGET_BLOCKS: usize = 1024;
const GBA_EFFECT_GRAPH_SEED_IMPORT_TARGET_SEEDS: usize = 64;
const GBA_EFFECT_GRAPH_PARALLEL_MIN_RANGES: usize = 2;
const GBA_EFFECT_GRAPH_THUMB_COPY_PAIR_MIN_PAIR_COUNT: usize = 4;
const GBA_EFFECT_GRAPH_THUMB_COPY_PAIR_MAX_PAIR_COUNT: usize = GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT / 2;
const THUMB_BLOCK_TRANSFER_OPCODE_MASK: u16 = 0xF800;
const THUMB_LOAD_MULTIPLE_OPCODE_BITS: u16 = 0xC800;
const THUMB_STORE_MULTIPLE_OPCODE_BITS: u16 = 0xC000;
const THUMB_HIGH_REGISTER_CLASS_MASK: u16 = 0xFC00;
const THUMB_HIGH_REGISTER_CLASS_BITS: u16 = 0x4400;
const THUMB_HIGH_REGISTER_OPERATION_MASK: u16 = 0x0300;
const THUMB_HIGH_REGISTER_BRANCH_EXCHANGE_BITS: u16 = 0x0300;
const THUMB_HIGH_REGISTER_DESTINATION_HIGH_BIT: u16 = 1 << 7;

const fn gba_effect_graph_summary_partitioning() -> EffectGraphPipelinePartitioning {
    EffectGraphPipelinePartitioning::new(GBA_EFFECT_GRAPH_SUMMARY_RANGE_TARGET_BLOCKS, GBA_EFFECT_GRAPH_PARALLEL_MIN_RANGES)
}

const fn gba_effect_graph_import_partitioning() -> EffectGraphPipelinePartitioning {
    EffectGraphPipelinePartitioning::new(GBA_EFFECT_GRAPH_IMPORT_RANGE_TARGET_BLOCKS, GBA_EFFECT_GRAPH_PARALLEL_MIN_RANGES)
}

const fn gba_effect_graph_seed_import_partitioning() -> EffectGraphPipelinePartitioning {
    EffectGraphPipelinePartitioning::new(GBA_EFFECT_GRAPH_SEED_IMPORT_TARGET_SEEDS, GBA_EFFECT_GRAPH_PARALLEL_MIN_RANGES)
}

const fn gba_effect_graph_independent_range_partitioning() -> EffectGraphPipelinePartitioning {
    EffectGraphPipelinePartitioning::new(1, GBA_EFFECT_GRAPH_PARALLEL_MIN_RANGES)
}

#[derive(Debug, Default)]
pub(in crate::runtime_gba_effect_graph_startup_analysis) struct RuntimeGbaEffectGraphStartupBuildScratch {
    pub(in crate::runtime_gba_effect_graph_startup_analysis) ranges: RuntimeGbaEffectGraphAnalysisRangeScratch,
    pub(in crate::runtime_gba_effect_graph_startup_analysis) instruction_facts: RuntimeGbaEffectGraphInstructionFactScratch,
    pub(in crate::runtime_gba_effect_graph_startup_analysis) arm_audit: EffectGraphAuditBuildScratch,
    pub(in crate::runtime_gba_effect_graph_startup_analysis) thumb_audit: EffectGraphAuditBuildScratch,
    pub(in crate::runtime_gba_effect_graph_startup_analysis) imports:
        runtime_gba_effect_graph_prepared_import_batches::RuntimeGbaEffectGraphPreparedImportScratch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphSummaryHit {
    instruction_set: EffectInstructionSet,
    summary_handle: EffectGraphSummaryHandle,
    summary_record: EffectGraphSummaryRecord,
}

impl RuntimeGbaEffectGraphSummaryHit {
    pub const fn instruction_set(self) -> EffectInstructionSet {
        self.instruction_set
    }

    pub const fn summary_handle(self) -> EffectGraphSummaryHandle {
        self.summary_handle
    }

    pub const fn summary_record(self) -> EffectGraphSummaryRecord {
        self.summary_record
    }

    pub const fn instruction_count(self) -> u32 {
        self.summary_record.instruction_count()
    }

    pub const fn is_straight_line_optimizable_candidate(self) -> bool {
        self.summary_record.is_straight_line_optimizable_candidate()
    }
}

#[derive(Debug)]
pub struct RuntimeGbaEffectGraphStartupAnalysis {
    audited_byte_count: usize,
    build_range_stats: RuntimeGbaEffectGraphBuildRangeStats,
    build_phase_stats: RuntimeGbaEffectGraphBuildPhaseStats,
    arm_linear_summary: EffectGraphAuditSummary,
    arm_linear_prepared_bundle: EffectGraphPreparedSummaryBundle,
    arm_linear_bundle_stats: RuntimeGbaEffectGraphBundleStats,
    thumb_linear_summary: EffectGraphAuditSummary,
    thumb_linear_prepared_bundle: EffectGraphPreparedSummaryBundle,
    thumb_linear_bundle_stats: RuntimeGbaEffectGraphBundleStats,
    bulk_memory_plan_imports: RuntimeGbaEffectGraphBulkMemoryPlanImportBatches,
    static_prepared_entry_imports: RuntimeGbaEffectGraphPreparedEntryImportBatches,
}

impl RuntimeGbaEffectGraphStartupAnalysis {
    pub const fn audited_byte_count(&self) -> usize {
        self.audited_byte_count
    }

    pub const fn build_range_stats(&self) -> RuntimeGbaEffectGraphBuildRangeStats {
        self.build_range_stats
    }

    pub const fn build_phase_stats(&self) -> RuntimeGbaEffectGraphBuildPhaseStats {
        self.build_phase_stats
    }

    pub const fn arm_linear_summary(&self) -> &EffectGraphAuditSummary {
        &self.arm_linear_summary
    }

    pub const fn arm_linear_bundle(&self) -> &EffectGraphSummaryBundle {
        self.arm_linear_prepared_bundle.summary_bundle()
    }

    pub const fn arm_linear_prepared_bundle(&self) -> &EffectGraphPreparedSummaryBundle {
        &self.arm_linear_prepared_bundle
    }

    pub const fn arm_linear_bundle_stats(&self) -> RuntimeGbaEffectGraphBundleStats {
        self.arm_linear_bundle_stats
    }

    pub const fn thumb_linear_summary(&self) -> &EffectGraphAuditSummary {
        &self.thumb_linear_summary
    }

    pub const fn thumb_linear_bundle(&self) -> &EffectGraphSummaryBundle {
        self.thumb_linear_prepared_bundle.summary_bundle()
    }

    pub const fn thumb_linear_prepared_bundle(&self) -> &EffectGraphPreparedSummaryBundle {
        &self.thumb_linear_prepared_bundle
    }

    pub const fn thumb_linear_bundle_stats(&self) -> RuntimeGbaEffectGraphBundleStats {
        self.thumb_linear_bundle_stats
    }

    pub(crate) const fn bulk_memory_plan_imports(&self) -> &RuntimeGbaEffectGraphBulkMemoryPlanImportBatches {
        &self.bulk_memory_plan_imports
    }

    pub fn static_prepared_register_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedRegisterEntryImport] {
        self.static_prepared_entry_imports
            .static_prepared_register_entry_imports()
    }

    pub fn static_prepared_block_memory_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport] {
        self.static_prepared_entry_imports
            .static_prepared_block_memory_entry_imports()
    }

    pub fn static_prepared_control_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedControlEntryImport] {
        self.static_prepared_entry_imports
            .static_prepared_control_entry_imports()
    }

    pub fn static_prepared_entry_import_batches(&self) -> &[RuntimeGbaEffectGraphPreparedEntryImportBatch] {
        self.static_prepared_entry_imports.batches()
    }

    pub fn static_prepared_entry_imports(&self) -> &RuntimeGbaEffectGraphPreparedEntryImportBatches {
        &self.static_prepared_entry_imports
    }

    pub const fn static_prepared_package_stats(&self) -> RuntimeGbaEffectGraphPreparedPackageStats {
        self.static_prepared_entry_imports.package_stats()
    }

    pub fn usable_summary_for_entry(
        &self,
        entry_address: u64,
        instruction_set: EffectInstructionSet,
        execution_snapshot: &EffectGraphExecutionSnapshot<'_>,
    ) -> Option<RuntimeGbaEffectGraphSummaryHit> {
        let summary_bundle = match instruction_set {
            EffectInstructionSet::ARM7TDMI_ARM => self.arm_linear_bundle(),
            EffectInstructionSet::ARM7TDMI_THUMB => self.thumb_linear_bundle(),
            _ => return None,
        };
        let summary_handle = summary_bundle.summary_handle_for_entry(entry_address, instruction_set)?;
        summary_bundle
            .summary_is_usable(summary_handle, execution_snapshot)
            .then(|| summary_hit_for_handle(summary_bundle, instruction_set, summary_handle))
            .flatten()
    }

    pub fn usable_summary_containing_address(
        &self,
        address: u64,
        instruction_set: EffectInstructionSet,
        execution_snapshot: &EffectGraphExecutionSnapshot<'_>,
    ) -> Option<RuntimeGbaEffectGraphSummaryHit> {
        let summary_bundle = match instruction_set {
            EffectInstructionSet::ARM7TDMI_ARM => self.arm_linear_bundle(),
            EffectInstructionSet::ARM7TDMI_THUMB => self.thumb_linear_bundle(),
            _ => return None,
        };
        let summary_handle = summary_bundle.summary_handle_containing_address(address, instruction_set)?;
        summary_bundle
            .summary_is_usable(summary_handle, execution_snapshot)
            .then(|| summary_hit_for_handle(summary_bundle, instruction_set, summary_handle))
            .flatten()
    }

    pub fn summary_for_entry(
        &self,
        entry_address: u64,
        instruction_set: EffectInstructionSet,
    ) -> Option<RuntimeGbaEffectGraphSummaryHit> {
        let summary_bundle = match instruction_set {
            EffectInstructionSet::ARM7TDMI_ARM => self.arm_linear_bundle(),
            EffectInstructionSet::ARM7TDMI_THUMB => self.thumb_linear_bundle(),
            _ => return None,
        };
        let summary_handle = summary_bundle.summary_handle_for_entry(entry_address, instruction_set)?;

        summary_hit_for_handle(summary_bundle, instruction_set, summary_handle)
    }

    pub fn summary_containing_address(
        &self,
        address: u64,
        instruction_set: EffectInstructionSet,
    ) -> Option<RuntimeGbaEffectGraphSummaryHit> {
        let summary_bundle = match instruction_set {
            EffectInstructionSet::ARM7TDMI_ARM => self.arm_linear_bundle(),
            EffectInstructionSet::ARM7TDMI_THUMB => self.thumb_linear_bundle(),
            _ => return None,
        };
        let summary_handle = summary_bundle.summary_handle_containing_address(address, instruction_set)?;

        summary_hit_for_handle(summary_bundle, instruction_set, summary_handle)
    }
}

fn summary_hit_for_handle(
    summary_bundle: &EffectGraphSummaryBundle,
    instruction_set: EffectInstructionSet,
    summary_handle: EffectGraphSummaryHandle,
) -> Option<RuntimeGbaEffectGraphSummaryHit> {
    Some(RuntimeGbaEffectGraphSummaryHit {
        instruction_set,
        summary_handle,
        summary_record: summary_bundle.summary(summary_handle)?,
    })
}

pub fn build_runtime_gba_effect_graph_startup_analysis(
    rom_bytes: &[u8],
    max_byte_count: Option<usize>,
) -> RuntimeGbaEffectGraphStartupAnalysis {
    build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(rom_bytes, max_byte_count, &[], &[])
}

pub fn build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
    rom_bytes: &[u8],
    max_byte_count: Option<usize>,
    arm_seed_block_start_addresses: &[u64],
    thumb_seed_block_start_addresses: &[u64],
) -> RuntimeGbaEffectGraphStartupAnalysis {
    let build_started_at = Instant::now();
    let audited_byte_count = max_byte_count.unwrap_or(rom_bytes.len()).min(rom_bytes.len());
    let audited_rom_bytes = &rom_bytes[..audited_byte_count];
    let execution_snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
        EffectGraphNormalizedRegion::new(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, audited_byte_count as u64),
        audited_rom_bytes,
        EffectGraphExecutableRegionMutability::Immutable,
        GBA_EFFECT_GRAPH_ROM_REGION_GENERATION,
    )]);
    let Some((_region_slot, rom_region)) = execution_snapshot.region_containing_address(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS) else {
        return empty_runtime_gba_effect_graph_startup_analysis(audited_byte_count);
    };

    let mut build_scratch = RuntimeGbaEffectGraphStartupBuildScratch::default();
    let build_range_stats = linear_build_range_stats(rom_region);
    let audit_started_at = Instant::now();
    let audit_output = build_linear_audit_reports(rom_region, arm_seed_block_start_addresses, thumb_seed_block_start_addresses, &mut build_scratch);
    let audit_elapsed_nanoseconds = saturating_nanoseconds(audit_started_at.elapsed());
    let range_elapsed_nanoseconds = audit_output.range_elapsed_nanoseconds();
    let instruction_fact_elapsed_nanoseconds = audit_output.instruction_fact_elapsed_nanoseconds();
    let flow_graph_elapsed_nanoseconds = audit_output.flow_graph_elapsed_nanoseconds();
    let (arm_report, thumb_report) = audit_output.into_reports();
    let summary_started_at = Instant::now();
    let (arm_bundle, thumb_bundle) = build_summary_bundles(&execution_snapshot, &arm_report, &thumb_report, GBA_EFFECT_GRAPH_STARTUP_BUNDLE_GENERATION);
    let summary_elapsed_nanoseconds = saturating_nanoseconds(summary_started_at.elapsed());
    let arm_linear_prepared_bundle = EffectGraphPreparedSummaryBundle::new(arm_bundle);
    let thumb_linear_prepared_bundle = EffectGraphPreparedSummaryBundle::new(thumb_bundle);
    let ((arm_bundle_stats, thumb_bundle_stats), (prepared_imports, bulk_memory_plan_imports, import_elapsed_nanoseconds)) = rayon::join(
        || {
            rayon::join(
                || bundle_stats(&arm_linear_prepared_bundle, &execution_snapshot),
                || bundle_stats(&thumb_linear_prepared_bundle, &execution_snapshot),
            )
        },
        || {
            let import_started_at = Instant::now();
            let (prepared_imports, bulk_memory_plan_imports) = rayon::join(
                || static_prepared_entry_imports_from_reports(rom_region, &arm_report, &thumb_report, &mut build_scratch),
                || effect_graph_bulk_memory_plan_imports_from_prepared_bundles(&arm_linear_prepared_bundle, &thumb_linear_prepared_bundle),
            );
            let bulk_memory_plan_imports =
                bulk_memory_plan_imports.with_dense_prefix_plan_imports(prepared_imports.static_prepared_block_memory_entry_imports());
            (prepared_imports, bulk_memory_plan_imports, saturating_nanoseconds(import_started_at.elapsed()))
        },
    );
    let build_phase_stats = RuntimeGbaEffectGraphBuildPhaseStats::new(
        saturating_nanoseconds(build_started_at.elapsed()),
        range_elapsed_nanoseconds,
        instruction_fact_elapsed_nanoseconds,
        flow_graph_elapsed_nanoseconds,
        audit_elapsed_nanoseconds,
        summary_elapsed_nanoseconds,
        import_elapsed_nanoseconds,
    );

    RuntimeGbaEffectGraphStartupAnalysis {
        audited_byte_count,
        build_range_stats,
        build_phase_stats,
        arm_linear_summary: arm_report.into_summary(),
        arm_linear_prepared_bundle,
        arm_linear_bundle_stats: arm_bundle_stats,
        thumb_linear_summary: thumb_report.into_summary(),
        thumb_linear_prepared_bundle,
        thumb_linear_bundle_stats: thumb_bundle_stats,
        bulk_memory_plan_imports,
        static_prepared_entry_imports: prepared_imports,
    }
}

pub(crate) fn build_runtime_gba_effect_graph_seeded_startup_analysis_from_seed_addresses(
    rom_bytes: &[u8],
    max_byte_count: Option<usize>,
    arm_seed_block_start_addresses: &[u64],
    thumb_seed_block_start_addresses: &[u64],
) -> RuntimeGbaEffectGraphStartupAnalysis {
    let build_started_at = Instant::now();
    let audited_byte_count = max_byte_count.unwrap_or(rom_bytes.len()).min(rom_bytes.len());
    let audited_rom_bytes = &rom_bytes[..audited_byte_count];
    let execution_snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
        EffectGraphNormalizedRegion::new(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, audited_byte_count as u64),
        audited_rom_bytes,
        EffectGraphExecutableRegionMutability::Immutable,
        GBA_EFFECT_GRAPH_ROM_REGION_GENERATION,
    )]);
    let Some((_region_slot, rom_region)) = execution_snapshot.region_containing_address(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS) else {
        return empty_runtime_gba_effect_graph_startup_analysis(audited_byte_count);
    };

    let mut build_scratch = RuntimeGbaEffectGraphStartupBuildScratch::default();
    let build_range_stats = seeded_build_range_stats(rom_region, arm_seed_block_start_addresses, thumb_seed_block_start_addresses);
    let audit_started_at = Instant::now();
    let audit_output = build_seeded_audit_reports(rom_region, arm_seed_block_start_addresses, thumb_seed_block_start_addresses, &mut build_scratch);
    let audit_elapsed_nanoseconds = saturating_nanoseconds(audit_started_at.elapsed());
    let range_elapsed_nanoseconds = audit_output.range_elapsed_nanoseconds();
    let instruction_fact_elapsed_nanoseconds = audit_output.instruction_fact_elapsed_nanoseconds();
    let flow_graph_elapsed_nanoseconds = audit_output.flow_graph_elapsed_nanoseconds();
    let (arm_report, thumb_report) = audit_output.into_reports();
    let summary_started_at = Instant::now();
    let (arm_bundle, thumb_bundle) = build_summary_bundles(&execution_snapshot, &arm_report, &thumb_report, GBA_EFFECT_GRAPH_REFINED_BUNDLE_GENERATION);
    let summary_elapsed_nanoseconds = saturating_nanoseconds(summary_started_at.elapsed());
    let arm_linear_prepared_bundle = EffectGraphPreparedSummaryBundle::new(arm_bundle);
    let thumb_linear_prepared_bundle = EffectGraphPreparedSummaryBundle::new(thumb_bundle);
    let ((arm_bundle_stats, thumb_bundle_stats), (prepared_imports, bulk_memory_plan_imports, import_elapsed_nanoseconds)) = rayon::join(
        || {
            rayon::join(
                || bundle_stats(&arm_linear_prepared_bundle, &execution_snapshot),
                || bundle_stats(&thumb_linear_prepared_bundle, &execution_snapshot),
            )
        },
        || {
            let import_started_at = Instant::now();
            let (prepared_imports, bulk_memory_plan_imports) = rayon::join(
                || {
                    static_seeded_prepared_entry_imports_from_reports(
                        rom_region,
                        &arm_report,
                        &thumb_report,
                        thumb_seed_block_start_addresses,
                        &mut build_scratch,
                    )
                },
                || effect_graph_bulk_memory_plan_imports_from_prepared_bundles(&arm_linear_prepared_bundle, &thumb_linear_prepared_bundle),
            );
            let bulk_memory_plan_imports =
                bulk_memory_plan_imports.with_dense_prefix_plan_imports(prepared_imports.static_prepared_block_memory_entry_imports());
            (prepared_imports, bulk_memory_plan_imports, saturating_nanoseconds(import_started_at.elapsed()))
        },
    );
    let build_phase_stats = RuntimeGbaEffectGraphBuildPhaseStats::new(
        saturating_nanoseconds(build_started_at.elapsed()),
        range_elapsed_nanoseconds,
        instruction_fact_elapsed_nanoseconds,
        flow_graph_elapsed_nanoseconds,
        audit_elapsed_nanoseconds,
        summary_elapsed_nanoseconds,
        import_elapsed_nanoseconds,
    );

    RuntimeGbaEffectGraphStartupAnalysis {
        audited_byte_count,
        build_range_stats,
        build_phase_stats,
        arm_linear_summary: arm_report.into_summary(),
        arm_linear_prepared_bundle,
        arm_linear_bundle_stats: arm_bundle_stats,
        thumb_linear_summary: thumb_report.into_summary(),
        thumb_linear_prepared_bundle,
        thumb_linear_bundle_stats: thumb_bundle_stats,
        bulk_memory_plan_imports,
        static_prepared_entry_imports: prepared_imports,
    }
}

pub(crate) fn empty_runtime_gba_effect_graph_startup_analysis(audited_byte_count: usize) -> RuntimeGbaEffectGraphStartupAnalysis {
    let arm_linear_prepared_bundle = EffectGraphPreparedSummaryBundle::new(EffectGraphSummaryBundle::new(
        GBA_EFFECT_GRAPH_STARTUP_BUNDLE_GENERATION,
        Vec::new(),
        Vec::new(),
    ));
    let thumb_linear_prepared_bundle = EffectGraphPreparedSummaryBundle::new(EffectGraphSummaryBundle::new(
        GBA_EFFECT_GRAPH_STARTUP_BUNDLE_GENERATION,
        Vec::new(),
        Vec::new(),
    ));

    RuntimeGbaEffectGraphStartupAnalysis {
        audited_byte_count,
        build_range_stats: RuntimeGbaEffectGraphBuildRangeStats::default(),
        build_phase_stats: RuntimeGbaEffectGraphBuildPhaseStats::default(),
        arm_linear_summary: EffectGraphAuditSummary::default(),
        arm_linear_bundle_stats: RuntimeGbaEffectGraphBundleStats::default(),
        arm_linear_prepared_bundle,
        thumb_linear_summary: EffectGraphAuditSummary::default(),
        thumb_linear_bundle_stats: RuntimeGbaEffectGraphBundleStats::default(),
        thumb_linear_prepared_bundle,
        bulk_memory_plan_imports: RuntimeGbaEffectGraphBulkMemoryPlanImportBatches::default(),
        static_prepared_entry_imports: RuntimeGbaEffectGraphPreparedEntryImportBatches::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GBA_EFFECT_GRAPH_ANALYSIS_RANGE_TARGET_BYTES, GBA_EFFECT_GRAPH_PARALLEL_MIN_RANGES, GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS,
        GBA_EFFECT_GRAPH_SUMMARY_RANGE_TARGET_BLOCKS, build_runtime_gba_effect_graph_seeded_startup_analysis_from_seed_addresses,
        build_runtime_gba_effect_graph_startup_analysis, build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses, classify_arm_instruction,
        classify_thumb_instruction,
    };
    use emulation_arm_core::ArmExecutionMode;
    use emulation_common_effect_graph_pipeline::{
        EffectGraphBulkMemoryPlanKind, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphExecutionSnapshot,
        EffectGraphInstructionClass, EffectGraphMemoryEffectKind, EffectGraphMemoryEffectLayout, EffectGraphNormalizedRegion, EffectInstructionSet,
        build_effect_graph_audit_with_seed_addresses, build_effect_graph_summary_bundle_from_blocks, build_effect_graph_summary_bundle_from_blocks_parallel,
    };
    use emulation_common_effect_graph_representations::{
        EffectGraphExecutableSpanLoweringClass, EffectGraphPreparedControlEntryKind, EffectGraphPreparedExitKind, EffectGraphPreparedMemoryEntryKind,
        EffectGraphPreparedVectorLaneKind,
    };

    #[test]
    fn arm_branch_opcode_emits_branch_edge() {
        let instruction = classify_arm_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, 0xEA00_0001);

        assert_eq!(instruction.class(), EffectGraphInstructionClass::Branch);
        assert_eq!(instruction.edges().len(), 1);
        assert_eq!(instruction.edges()[0].target_address(), Some(0x0800_000C));
    }

    #[test]
    fn thumb_conditional_back_branch_emits_loop_shape() {
        let instruction = classify_thumb_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4, 0xD1FC);

        assert_eq!(instruction.class(), EffectGraphInstructionClass::Branch);
        assert_eq!(instruction.edges().len(), 2);
        assert_eq!(instruction.edges()[0].target_address(), Some(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS));
    }

    #[test]
    fn arm_block_memory_opcode_records_transfer_direction() {
        let store_multiple = classify_arm_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, 0xE880_0003);
        let load_multiple = classify_arm_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4, 0xE890_0003);

        assert_eq!(store_multiple.class(), EffectGraphInstructionClass::BlockMemory);
        assert_eq!(store_multiple.memory_effect_kind(), EffectGraphMemoryEffectKind::BlockWrite);
        assert_eq!(store_multiple.memory_operand_shape().base_register_index(), Some(0));
        assert_eq!(store_multiple.memory_operand_shape().access_byte_width(), 4);
        assert_eq!(store_multiple.memory_operand_shape().access_count(), 2);
        assert_eq!(store_multiple.memory_operand_shape().data_register_mask(), 0x0003);
        assert!(
            store_multiple
                .memory_operand_shape()
                .block_transfer_increments_address()
        );
        assert!(
            !store_multiple
                .memory_operand_shape()
                .block_transfer_pre_indexes()
        );
        assert!(
            !store_multiple
                .memory_operand_shape()
                .block_transfer_writes_back()
        );
        assert_eq!(
            store_multiple
                .memory_operand_shape()
                .ordered_data_register_index(0),
            Some(0)
        );
        assert_eq!(
            store_multiple
                .memory_operand_shape()
                .ordered_data_register_index(1),
            Some(1)
        );
        assert_eq!(load_multiple.class(), EffectGraphInstructionClass::BlockMemory);
        assert_eq!(load_multiple.memory_effect_kind(), EffectGraphMemoryEffectKind::BlockRead);
    }

    #[test]
    fn thumb_block_memory_opcode_records_transfer_direction() {
        let store_multiple = classify_thumb_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, 0xC003);
        let load_multiple = classify_thumb_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2, 0xC803);
        let push = classify_thumb_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4, 0xB503);
        let pop = classify_thumb_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 6, 0xBC03);
        let pop_program_counter = classify_thumb_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 8, 0xBD03);

        assert_eq!(store_multiple.memory_effect_kind(), EffectGraphMemoryEffectKind::BlockWrite);
        assert_eq!(store_multiple.memory_operand_shape().base_register_index(), Some(0));
        assert_eq!(store_multiple.memory_operand_shape().access_count(), 2);
        assert_eq!(store_multiple.memory_operand_shape().data_register_mask(), 0x0003);
        assert!(
            store_multiple
                .memory_operand_shape()
                .block_transfer_increments_address()
        );
        assert!(
            !store_multiple
                .memory_operand_shape()
                .block_transfer_pre_indexes()
        );
        assert!(
            store_multiple
                .memory_operand_shape()
                .block_transfer_writes_back()
        );
        assert_eq!(
            store_multiple
                .memory_operand_shape()
                .ordered_data_register_index(0),
            Some(0)
        );
        assert_eq!(
            store_multiple
                .memory_operand_shape()
                .ordered_data_register_index(1),
            Some(1)
        );
        assert_eq!(load_multiple.memory_effect_kind(), EffectGraphMemoryEffectKind::BlockRead);
        assert_eq!(push.memory_effect_kind(), EffectGraphMemoryEffectKind::BlockWrite);
        assert_eq!(push.memory_operand_shape().base_register_index(), Some(13));
        assert_eq!(push.memory_operand_shape().data_register_mask(), (1 << 14) | 0x0003);
        assert_eq!(push.memory_operand_shape().ordered_data_register_index(2), Some(14));
        assert!(!push.memory_operand_shape().block_transfer_increments_address());
        assert!(push.memory_operand_shape().block_transfer_pre_indexes());
        assert!(push.memory_operand_shape().block_transfer_writes_back());
        assert_eq!(pop.memory_effect_kind(), EffectGraphMemoryEffectKind::BlockRead);
        assert_eq!(pop_program_counter.class(), EffectGraphInstructionClass::BlockMemory);
        assert_eq!(pop_program_counter.memory_effect_kind(), EffectGraphMemoryEffectKind::BlockRead);
        assert_eq!(pop_program_counter.memory_operand_shape().base_register_index(), Some(13));
        assert_eq!(pop_program_counter.memory_operand_shape().data_register_mask(), (1 << 15) | 0x0003);
        assert_eq!(
            pop_program_counter
                .memory_operand_shape()
                .ordered_data_register_index(2),
            Some(15)
        );
        assert_eq!(pop_program_counter.edges().len(), 1);
        assert!(pop_program_counter.fallthrough_address().is_none());
    }

    #[test]
    fn parallel_summary_bundle_build_matches_serial_bundle_build() {
        let instruction_count = GBA_EFFECT_GRAPH_SUMMARY_RANGE_TARGET_BLOCKS
            .saturating_mul(GBA_EFFECT_GRAPH_PARALLEL_MIN_RANGES)
            .saturating_add(8);
        let rom_bytes = vec![0; instruction_count.saturating_mul(2)];
        let seed_addresses: Vec<_> = (0..instruction_count)
            .map(|instruction_index| GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + instruction_index.saturating_mul(2) as u64)
            .collect();
        let instruction_facts: Vec<_> = seed_addresses
            .iter()
            .copied()
            .map(|address| classify_thumb_instruction(address, 0xE000))
            .collect();
        let build_report = build_effect_graph_audit_with_seed_addresses(instruction_facts, &seed_addresses);
        assert!(build_report.blocks().len() >= GBA_EFFECT_GRAPH_SUMMARY_RANGE_TARGET_BLOCKS.saturating_mul(GBA_EFFECT_GRAPH_PARALLEL_MIN_RANGES));

        let execution_snapshot = EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, rom_bytes.len() as u64),
            &rom_bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            7,
        )]);
        let serial_bundle = build_effect_graph_summary_bundle_from_blocks(&execution_snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 11);
        let parallel_bundle = build_effect_graph_summary_bundle_from_blocks_parallel(
            &execution_snapshot,
            &build_report,
            EffectInstructionSet::ARM7TDMI_THUMB,
            11,
            GBA_EFFECT_GRAPH_SUMMARY_RANGE_TARGET_BLOCKS,
            GBA_EFFECT_GRAPH_PARALLEL_MIN_RANGES,
        );

        assert_eq!(parallel_bundle, serial_bundle);
    }

    #[test]
    fn arm_single_transfer_opcode_records_operand_shape() {
        let store_word = classify_arm_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, 0xE581_200C);
        let load_byte_register_offset = classify_arm_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4, 0xE7D1_2003);

        assert_eq!(store_word.memory_operand_shape().base_register_index(), Some(1));
        assert_eq!(store_word.memory_operand_shape().data_register_index(), Some(2));
        assert_eq!(store_word.memory_operand_shape().access_byte_width(), 4);
        assert_eq!(store_word.memory_operand_shape().immediate_offset(), 12);
        assert_eq!(
            load_byte_register_offset
                .memory_operand_shape()
                .base_register_index(),
            Some(1)
        );
        assert_eq!(
            load_byte_register_offset
                .memory_operand_shape()
                .data_register_index(),
            Some(2)
        );
        assert_eq!(
            load_byte_register_offset
                .memory_operand_shape()
                .index_register_index(),
            Some(3)
        );
        assert_eq!(
            load_byte_register_offset
                .memory_operand_shape()
                .access_byte_width(),
            1
        );
    }

    #[test]
    fn arm_halfword_transfer_opcode_records_operand_shape() {
        let load_halfword = classify_arm_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, 0xE1D2_10B4);
        let store_halfword = classify_arm_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4, 0xE1C2_30B8);

        assert_eq!(load_halfword.class(), EffectGraphInstructionClass::MemoryRead);
        assert_eq!(load_halfword.memory_effect_kind(), EffectGraphMemoryEffectKind::Read);
        assert_eq!(load_halfword.memory_operand_shape().base_register_index(), Some(2));
        assert_eq!(load_halfword.memory_operand_shape().data_register_index(), Some(1));
        assert_eq!(load_halfword.memory_operand_shape().access_byte_width(), 2);
        assert_eq!(load_halfword.memory_operand_shape().immediate_offset(), 4);
        assert_eq!(store_halfword.class(), EffectGraphInstructionClass::MemoryWrite);
        assert_eq!(store_halfword.memory_effect_kind(), EffectGraphMemoryEffectKind::Write);
        assert_eq!(store_halfword.memory_operand_shape().base_register_index(), Some(2));
        assert_eq!(store_halfword.memory_operand_shape().data_register_index(), Some(3));
        assert_eq!(store_halfword.memory_operand_shape().access_byte_width(), 2);
        assert_eq!(store_halfword.memory_operand_shape().immediate_offset(), 8);
    }

    #[test]
    fn thumb_load_store_opcode_records_operand_shape() {
        let literal_load = classify_thumb_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, 0x4902);
        let immediate_word_load = classify_thumb_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2, 0x6851);
        let register_byte_store = classify_thumb_instruction(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4, 0x54D1);

        assert_eq!(literal_load.memory_operand_shape().base_register_index(), Some(15));
        assert_eq!(literal_load.memory_operand_shape().data_register_index(), Some(1));
        assert_eq!(literal_load.memory_operand_shape().immediate_offset(), 8);
        assert_eq!(immediate_word_load.memory_operand_shape().base_register_index(), Some(2));
        assert_eq!(immediate_word_load.memory_operand_shape().data_register_index(), Some(1));
        assert_eq!(immediate_word_load.memory_operand_shape().access_byte_width(), 4);
        assert_eq!(immediate_word_load.memory_operand_shape().immediate_offset(), 4);
        assert_eq!(register_byte_store.memory_operand_shape().base_register_index(), Some(2));
        assert_eq!(register_byte_store.memory_operand_shape().data_register_index(), Some(1));
        assert_eq!(
            register_byte_store
                .memory_operand_shape()
                .index_register_index(),
            Some(3)
        );
        assert_eq!(register_byte_store.memory_operand_shape().access_byte_width(), 1);
    }

    #[test]
    fn startup_analysis_builds_lookupable_arm_and_thumb_bundles() {
        let mut rom_bytes = vec![0u8; 16];
        rom_bytes[0..4].copy_from_slice(&0xEA00_0001u32.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, None);

        assert_eq!(analysis.audited_byte_count(), rom_bytes.len());
        assert_eq!(analysis.build_range_stats().arm_range_count(), 1);
        assert_eq!(analysis.build_range_stats().thumb_range_count(), 1);
        assert_eq!(analysis.build_range_stats().arm_seeded_range_count(), 0);
        assert_eq!(analysis.build_range_stats().thumb_seeded_range_count(), 0);
        let build_phase_stats = analysis.build_phase_stats();
        assert!(build_phase_stats.total_elapsed_nanoseconds() >= build_phase_stats.audit_elapsed_nanoseconds());
        assert!(build_phase_stats.audit_elapsed_nanoseconds() >= build_phase_stats.range_elapsed_nanoseconds());
        assert!(build_phase_stats.audit_elapsed_nanoseconds() >= build_phase_stats.instruction_fact_elapsed_nanoseconds());
        assert!(build_phase_stats.audit_elapsed_nanoseconds() >= build_phase_stats.flow_graph_elapsed_nanoseconds());
        assert_eq!(analysis.arm_linear_summary().instruction_count(), 4);
        assert_eq!(analysis.thumb_linear_summary().instruction_count(), 8);
        assert_eq!(analysis.arm_linear_bundle_stats().summary_count(), analysis.arm_linear_summary().block_count());
        assert_eq!(
            analysis.thumb_linear_bundle_stats().summary_count(),
            analysis.thumb_linear_summary().block_count()
        );
        assert_eq!(
            analysis.thumb_linear_bundle_stats().executable_span_count(),
            analysis
                .thumb_linear_summary()
                .straight_line_optimizable_block_count()
        );
        assert!(analysis.arm_linear_bundle_stats().first_summary_usable());
        assert!(analysis.thumb_linear_bundle_stats().first_summary_usable());
        assert_eq!(
            analysis
                .arm_linear_bundle_stats()
                .dense_memory_executor_contract_count(),
            analysis
                .arm_linear_prepared_bundle()
                .dense_memory_executor_contracts()
                .contract_count()
        );
        assert_eq!(
            analysis.thumb_linear_bundle_stats().bulk_memory_plan_count(),
            analysis
                .thumb_linear_prepared_bundle()
                .bulk_memory_plans()
                .plan_count()
        );
        assert!(
            analysis
                .summary_for_entry(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, EffectInstructionSet::ARM7TDMI_ARM)
                .is_some()
        );
        assert!(
            analysis
                .summary_containing_address(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2, EffectInstructionSet::ARM7TDMI_THUMB)
                .is_some()
        );
    }

    #[test]
    fn startup_analysis_partitions_full_rom_into_analysis_ranges() {
        let rom_bytes = vec![0u8; GBA_EFFECT_GRAPH_ANALYSIS_RANGE_TARGET_BYTES * 2 + 4];

        let analysis = build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
            &rom_bytes,
            Some(rom_bytes.len()),
            &[],
            &[
                GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS,
                GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2,
            ],
        );

        assert_eq!(analysis.build_range_stats().arm_range_count(), 3);
        assert_eq!(analysis.build_range_stats().thumb_range_count(), 3);
        assert_eq!(analysis.build_range_stats().bytes_per_range(), GBA_EFFECT_GRAPH_ANALYSIS_RANGE_TARGET_BYTES);
        assert_eq!(analysis.arm_linear_summary().instruction_count(), rom_bytes.len() / 4);
        assert_eq!(analysis.thumb_linear_summary().instruction_count(), rom_bytes.len() / 2);
    }

    #[test]
    fn startup_analysis_prepares_bulk_memory_plans_from_dense_effect_blocks() {
        let mut rom_bytes = vec![0u8; 16];
        rom_bytes[0..4].copy_from_slice(&0xE581_2000u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE581_2004u32.to_le_bytes());
        rom_bytes[8..12].copy_from_slice(&0xE581_2008u32.to_le_bytes());
        rom_bytes[12..16].copy_from_slice(&0xE581_200Cu32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let prepared_bundle = analysis.arm_linear_prepared_bundle();
        let effect_block_handle = prepared_bundle
            .summary_bundle()
            .executable_spans()
            .iter()
            .find_map(|span| span.executable_effect_block_handle())
            .expect("dense fill effect block");
        let plan = *prepared_bundle.bulk_memory_plans().plan(
            prepared_bundle
                .bulk_memory_plans()
                .plan_handle_for_effect_block(effect_block_handle),
        );

        assert_eq!(
            analysis
                .arm_linear_bundle_stats()
                .dense_memory_executor_contract_count(),
            1
        );
        assert_eq!(analysis.arm_linear_bundle_stats().bulk_memory_plan_count(), 1);
        assert_eq!(plan.kind(), EffectGraphBulkMemoryPlanKind::Fill);
        assert_eq!(plan.transfer_byte_count(), 16);
        assert_eq!(plan.vector_lane_plan().kind(), EffectGraphPreparedVectorLaneKind::Fill);
        assert_eq!(plan.vector_lane_plan().lane_byte_width(), 16);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_register_prefix_before_terminal_branch() {
        let mut rom_bytes = vec![0u8; 6];
        rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x2900u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_register_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[0].op_count(), 2);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xD1FC);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 10);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_register_prefix_before_terminal_unconditional_branch() {
        let mut rom_bytes = vec![0u8; 6];
        rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x2900u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xE7FCu16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_register_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[0].op_count(), 2);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::UnconditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xE7FC);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_control_entry_for_branch_only_arm_block() {
        let mut rom_bytes = vec![0u8; 4];
        rom_bytes[0..4].copy_from_slice(&0xBAFF_FFFEu32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_control_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(imports[0].kind(), EffectGraphPreparedControlEntryKind::TerminalBranch);
        assert_eq!(imports[0].instruction_count(), 1);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xBAFF_FFFE);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 12);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 8);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_register_prefix_before_terminal_call_as_fallthrough() {
        let mut rom_bytes = vec![0u8; 6];
        rom_bytes[0..2].copy_from_slice(&0x4669u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x2244u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xF000u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_register_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 2);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[0].op_count(), 2);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::StaticFallthrough);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 8);
        assert_eq!(imports[1].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2);
        assert_eq!(imports[1].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[1].op_count(), 1);
        let suffix_exit_contract = imports[1].exit_contract();
        assert_eq!(suffix_exit_contract.kind(), EffectGraphPreparedExitKind::StaticFallthrough);
        assert_eq!(suffix_exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 8);
    }

    #[test]
    fn startup_analysis_imports_register_tails_after_memory_before_terminal_call() {
        let mut rom_bytes = vec![0u8; 12];
        rom_bytes[0..2].copy_from_slice(&0x4800u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x3203u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0x4668u16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x1C21u16.to_le_bytes());
        rom_bytes[8..10].copy_from_slice(&0xF000u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_register_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 3);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2);
        assert_eq!(imports[0].op_count(), 3);
        assert_eq!(imports[0].exit_contract().kind(), EffectGraphPreparedExitKind::StaticFallthrough);
        assert_eq!(imports[0].exit_contract().fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 12);
        assert_eq!(imports[1].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 4);
        assert_eq!(imports[1].op_count(), 2);
        assert_eq!(imports[1].exit_contract().kind(), EffectGraphPreparedExitKind::StaticFallthrough);
        assert_eq!(imports[1].exit_contract().fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 12);
        assert_eq!(imports[2].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 6);
        assert_eq!(imports[2].op_count(), 1);
        assert_eq!(imports[2].exit_contract().kind(), EffectGraphPreparedExitKind::StaticFallthrough);
        assert_eq!(imports[2].exit_contract().fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 12);
    }

    #[test]
    fn startup_analysis_imports_register_prefix_before_first_memory_effect() {
        let mut rom_bytes = vec![0u8; 4];
        rom_bytes[0..2].copy_from_slice(&0xB022u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0xBC70u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_register_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[0].op_count(), 1);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::StaticFallthrough);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 6);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_block_memory_entries() {
        let mut rom_bytes = vec![0u8; 4];
        rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0xC307u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(imports[0].op_count(), 1);
        let layout = imports[0].memory_effect_layout();
        assert_eq!(layout.destination_base_register_index(), Some(3));
        assert_eq!(layout.data_register_mask(), 0x0007);
        assert_eq!(layout.ordered_data_register_index(0), Some(0));
        assert_eq!(layout.ordered_data_register_index(2), Some(2));
        assert!(layout.block_transfer_increments_address());
        assert!(!layout.block_transfer_pre_indexes());
        assert!(layout.block_transfer_writes_back());
    }

    #[test]
    fn startup_analysis_imports_thumb_store_multiple_base_in_list() {
        let mut rom_bytes = vec![0u8; 2];
        rom_bytes[0..2].copy_from_slice(&0xC309u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(imports[0].op_count(), 1);
        let layout = imports[0].memory_effect_layout();
        assert_eq!(layout.destination_base_register_index(), Some(3));
        assert_eq!(layout.data_register_mask(), 0x0009);
        assert_eq!(layout.ordered_data_register_index(0), Some(0));
        assert_eq!(layout.ordered_data_register_index(1), Some(3));
        assert!(layout.block_transfer_increments_address());
        assert!(!layout.block_transfer_pre_indexes());
        assert!(layout.block_transfer_writes_back());
    }

    #[test]
    fn startup_analysis_imports_thumb_store_multiple_subtract_branch_loop() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..2].copy_from_slice(&0xC004u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x3904u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(imports[0].op_count(), 2);
        let layout = imports[0].memory_effect_layout();
        assert_eq!(layout.destination_base_register_index(), Some(0));
        assert_eq!(layout.data_register_mask(), 1u16 << 2);
        assert_eq!(layout.transfer_byte_count(), 4);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xD1FC);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 10);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
    }

    #[test]
    fn startup_analysis_imports_thumb_load_multiple_base_in_list_without_writeback() {
        let mut rom_bytes = vec![0u8; 2];
        rom_bytes[0..2].copy_from_slice(&0xC903u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(imports[0].op_count(), 1);
        let layout = imports[0].memory_effect_layout();
        assert_eq!(layout.source_base_register_index(), Some(1));
        assert_eq!(layout.data_register_mask(), 0x0003);
        assert_eq!(layout.ordered_data_register_index(0), Some(0));
        assert_eq!(layout.ordered_data_register_index(1), Some(1));
        assert!(layout.block_transfer_increments_address());
        assert!(!layout.block_transfer_pre_indexes());
        assert!(!layout.block_transfer_writes_back());
    }

    #[test]
    fn startup_analysis_imports_single_thumb_pop_program_counter_block_memory_entry() {
        let mut rom_bytes = vec![0u8; 2];
        rom_bytes[0..2].copy_from_slice(&0xBD03u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(imports[0].op_count(), 1);
        let layout = imports[0].memory_effect_layout();
        assert_eq!(layout.destination_base_register_index(), Some(13));
        assert_eq!(layout.data_register_mask(), (1u16 << 15) | 0x0003);
        assert_eq!(layout.ordered_data_register_index(0), Some(0));
        assert_eq!(layout.ordered_data_register_index(1), Some(1));
        assert_eq!(layout.ordered_data_register_index(2), Some(15));
        assert!(layout.block_transfer_increments_address());
        assert!(!layout.block_transfer_pre_indexes());
        assert!(layout.block_transfer_writes_back());
    }

    #[test]
    fn startup_analysis_imports_tail_thumb_pop_program_counter_block_memory_entries() {
        let mut rom_bytes = vec![0u8; 10];
        rom_bytes[0..2].copy_from_slice(&0xBC38u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x4698u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0x46A1u16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x46AAu16.to_le_bytes());
        rom_bytes[8..10].copy_from_slice(&0xBDF0u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        let tail_import = imports
            .iter()
            .find(|entry_import| entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 8)
            .expect("expected tail pop-PC prepared block-memory entry");
        assert_eq!(tail_import.execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(tail_import.kind(), EffectGraphPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(tail_import.op_count(), 1);
        let layout = tail_import.memory_effect_layout();
        assert_eq!(layout.destination_base_register_index(), Some(13));
        assert_eq!(layout.data_register_mask(), 0x80F0);
        assert_eq!(layout.ordered_data_register_index(0), Some(4));
        assert_eq!(layout.ordered_data_register_index(4), Some(15));
        assert!(layout.block_transfer_increments_address());
        assert!(!layout.block_transfer_pre_indexes());
        assert!(layout.block_transfer_writes_back());
    }

    #[test]
    fn startup_analysis_imports_thumb_single_register_block_copy_pairs() {
        let mut rom_bytes = vec![0u8; 32];
        for pair_index in 0..4 {
            let byte_offset = pair_index * 4;
            rom_bytes[byte_offset..byte_offset + 2].copy_from_slice(&0xCB01u16.to_le_bytes());
            rom_bytes[byte_offset + 2..byte_offset + 4].copy_from_slice(&0xC101u16.to_le_bytes());
        }
        rom_bytes[16..18].copy_from_slice(&0x3A10u16.to_le_bytes());
        rom_bytes[18..20].copy_from_slice(&0x2A0Fu16.to_le_bytes());
        rom_bytes[20..22].copy_from_slice(&0xD8F4u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let import = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .find(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32
                    && entry_import.execution_mode() == ArmExecutionMode::Thumb
                    && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::BlockMemory
                    && entry_import.op_count() == 10
            })
            .copied()
            .expect("expected Thumb copy-pair prepared block-memory entry");

        assert_eq!(import.memory_effect_layout(), EffectGraphMemoryEffectLayout::copy(3, 1, 0, 4, 4, 0, 0));
        assert_eq!(import.exit_contract().terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 20);
        assert_eq!(import.exit_contract().terminal_opcode_bits(), 0xD8F4);
        assert_eq!(import.exit_contract().fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 24);
        assert_eq!(import.exit_contract().taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
    }

    #[test]
    fn startup_analysis_imports_long_thumb_single_register_block_copy_pairs() {
        let pair_count = 17usize;
        let mut rom_bytes = vec![0u8; pair_count * 4 + 2];
        for pair_index in 0..pair_count {
            let byte_offset = pair_index * 4;
            rom_bytes[byte_offset..byte_offset + 2].copy_from_slice(&0xC804u16.to_le_bytes());
            rom_bytes[byte_offset + 2..byte_offset + 4].copy_from_slice(&0xC104u16.to_le_bytes());
        }

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let import = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .find(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32
                    && entry_import.execution_mode() == ArmExecutionMode::Thumb
                    && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::BlockMemory
            })
            .copied()
            .expect("expected long Thumb copy-pair prepared block-memory entry");

        assert_eq!(import.op_count(), 34);
        assert_eq!(
            import.memory_effect_layout(),
            EffectGraphMemoryEffectLayout::copy(0, 1, 2, 4, pair_count as u32, 0, 0)
        );
        assert_eq!(import.exit_contract().fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 72);
    }

    #[test]
    fn seeded_startup_analysis_deduplicates_duplicate_pop_program_counter_imports() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[2..4].copy_from_slice(&0xBD00u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
            &rom_bytes,
            Some(rom_bytes.len()),
            &[],
            &[
                GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2,
                GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2,
            ],
        );
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .filter(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2
                    && entry_import.execution_mode() == ArmExecutionMode::Thumb
                    && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::BlockMemory
            })
            .collect();

        assert_eq!(imports.len(), 1);
    }

    #[test]
    fn startup_analysis_imports_thumb_pop_indirect_branch_exit() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..2].copy_from_slice(&0xBC02u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x4708u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let import = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .find(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32
                    && entry_import.execution_mode() == ArmExecutionMode::Thumb
                    && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::BlockMemory
            })
            .copied()
            .expect("expected Thumb POP import before BX");

        assert_eq!(import.op_count(), 1);
        let exit_contract = import.exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::IndirectBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0x4708);
        assert_eq!(exit_contract.fallthrough_program_counter(), 0);
        assert_eq!(exit_contract.taken_program_counter(), 0);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_dense_memory_entries() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..4].copy_from_slice(&0xE581_2000u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE581_3004u32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DenseMemory);
        assert_eq!(imports[0].op_count(), 2);
        let layout = imports[0].memory_effect_layout();
        assert_eq!(layout.destination_base_register_index(), Some(1));
        assert_eq!(layout.data_register_mask(), (1u16 << 2) | (1u16 << 3));
        assert_eq!(layout.ordered_data_register_index(0), Some(2));
        assert_eq!(layout.ordered_data_register_index(1), Some(3));
    }

    #[test]
    fn startup_analysis_imports_static_prepared_dense_memory_prefix_before_register_suffix() {
        let mut rom_bytes = vec![0u8; 12];
        rom_bytes[0..4].copy_from_slice(&0xE492_3004u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE480_3004u32.to_le_bytes());
        rom_bytes[8..12].copy_from_slice(&0xE150_0001u32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DenseMemory);
        assert_eq!(imports[0].op_count(), 2);
        let layout = imports[0].memory_effect_layout();
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.destination_base_register_index(), Some(0));
        assert_eq!(layout.data_register_index(), Some(3));
        assert_eq!(layout.transfer_count(), 1);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::StaticFallthrough);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 16);
    }

    #[test]
    fn startup_analysis_imports_isolated_thumb_shift_immediate_register_entry() {
        let mut rom_bytes = vec![0u8; 6];
        rom_bytes[0..2].copy_from_slice(&0x028Au16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x014Cu16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xE7FDu16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let register_imports = analysis.static_prepared_register_entry_imports();

        let first_shift = register_imports
            .iter()
            .copied()
            .find(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 && entry_import.execution_mode() == ArmExecutionMode::Thumb
            })
            .expect("isolated Thumb shift-immediate should import as a prepared register entry");
        assert_eq!(first_shift.op_count(), 1);
        assert_eq!(first_shift.exit_contract().kind(), EffectGraphPreparedExitKind::StaticFallthrough);
        assert_eq!(first_shift.exit_contract().fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 6);
    }

    #[test]
    fn startup_analysis_skips_static_prepared_dense_memory_prefix_before_register_suffix_and_conditional_branch() {
        let mut rom_bytes = vec![0u8; 16];
        rom_bytes[0..4].copy_from_slice(&0xE492_3004u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE480_3004u32.to_le_bytes());
        rom_bytes[8..12].copy_from_slice(&0xE150_0001u32.to_le_bytes());
        rom_bytes[12..16].copy_from_slice(&0xBAFF_FFFBu32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let memory_imports = analysis.static_prepared_block_memory_entry_imports();
        let register_imports = analysis.static_prepared_register_entry_imports();

        assert!(!memory_imports.iter().copied().any(|entry_import| {
            entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32
                && entry_import.execution_mode() == ArmExecutionMode::Arm
                && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::DenseMemory
        }));
        let register_import = register_imports
            .iter()
            .copied()
            .find(|entry_import| entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 8)
            .expect("dense memory suffix compare should import as a prepared register entry");
        assert_eq!(register_import.execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(register_import.op_count(), 1);
        let exit_contract = register_import.exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 12);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xBAFF_FFFB);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_register_suffix_after_dense_memory_prefix_before_conditional_branch() {
        let mut rom_bytes = vec![0u8; 16];
        rom_bytes[0..4].copy_from_slice(&0xE492_3004u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE480_3004u32.to_le_bytes());
        rom_bytes[8..12].copy_from_slice(&0xE150_0001u32.to_le_bytes());
        rom_bytes[12..16].copy_from_slice(&0xBAFF_FFFBu32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let register_imports = analysis.static_prepared_register_entry_imports();

        let register_import = register_imports
            .iter()
            .copied()
            .find(|entry_import| entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 8)
            .expect("dense memory suffix compare should import as a prepared register entry");
        assert_eq!(register_import.execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(register_import.op_count(), 1);
        let exit_contract = register_import.exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 12);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xBAFF_FFFB);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_dense_memory_prefix_before_forward_conditional_branch() {
        let mut rom_bytes = vec![0u8; 24];
        rom_bytes[0..4].copy_from_slice(&0xE492_3004u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE480_3004u32.to_le_bytes());
        rom_bytes[8..12].copy_from_slice(&0xE150_0001u32.to_le_bytes());
        rom_bytes[12..16].copy_from_slice(&0xBA00_0001u32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        let dense_memory_import = imports
            .iter()
            .copied()
            .find(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32
                    && entry_import.execution_mode() == ArmExecutionMode::Arm
                    && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::DenseMemory
            })
            .expect("dense memory prefix should import as a prepared block-memory entry");
        assert_eq!(dense_memory_import.op_count(), 2);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_direct_memory_suffix_inside_dense_memory_loop() {
        let mut rom_bytes = vec![0u8; 16];
        rom_bytes[0..4].copy_from_slice(&0xE492_3004u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE480_3004u32.to_le_bytes());
        rom_bytes[8..12].copy_from_slice(&0xE150_0001u32.to_le_bytes());
        rom_bytes[12..16].copy_from_slice(&0xBAFF_FFFBu32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let direct_suffix_import = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .find(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 4
                    && entry_import.execution_mode() == ArmExecutionMode::Arm
                    && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::DirectMemory
            })
            .expect("second memory op in dense loop should import as direct-memory alternate entry");

        assert_eq!(direct_suffix_import.op_count(), 2);
        assert!(!direct_suffix_import.memory_effect_layout().is_known());
        let exit_contract = direct_suffix_import.exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 12);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xBAFF_FFFB);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_direct_memory_entries() {
        let mut rom_bytes = vec![0u8; 4];
        rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x6851u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(imports[0].op_count(), 2);
        let layout = imports[0].memory_effect_layout();
        assert!(layout.is_read_effect());
        assert!(!layout.is_write_effect());
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.data_register_index(), Some(1));
        assert_eq!(layout.access_byte_width(), 4);
        assert_eq!(layout.source_start_offset(), 4);
    }

    #[test]
    fn startup_analysis_imports_seed_split_direct_memory_poll_loop_entry() {
        let mut rom_bytes = vec![0u8; 6];
        rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
            &rom_bytes,
            Some(rom_bytes.len()),
            &[],
            &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2],
        );
        let import = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .find(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32
                    && entry_import.execution_mode() == ArmExecutionMode::Thumb
                    && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::DirectMemory
            })
            .expect("seed-split memory fragment should import as a fused direct-memory poll loop");

        assert_eq!(import.op_count(), 2);
        let layout = import.memory_effect_layout();
        assert!(layout.is_read_effect());
        assert!(!layout.is_write_effect());
        assert_eq!(layout.source_base_register_index(), Some(3));
        assert_eq!(layout.data_register_index(), Some(0));
        assert_eq!(layout.access_byte_width(), 2);
        assert_eq!(layout.source_start_offset(), 0);
        let exit_contract = import.exit_contract();
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xD1FC);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 10);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);

        let summary = analysis
            .summary_containing_address(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, EffectInstructionSet::ARM7TDMI_THUMB)
            .expect("seed-split memory fragment should have a summary")
            .summary_record();
        assert_eq!(
            summary.executable_span_lowering_class(),
            Some(EffectGraphExecutableSpanLoweringClass::StraightLineMemoryReadEffect)
        );
    }

    #[test]
    fn startup_analysis_imports_static_prepared_arm_direct_memory_entry() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..4].copy_from_slice(&0xE592_1004u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(imports[0].op_count(), 1);
        let layout = imports[0].memory_effect_layout();
        assert!(layout.is_read_effect());
        assert!(!layout.is_write_effect());
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.data_register_index(), Some(1));
        assert_eq!(layout.access_byte_width(), 4);
        assert_eq!(layout.source_start_offset(), 4);
    }

    #[test]
    fn startup_analysis_imports_small_arm_store_multiple_block_memory_entry() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..4].copy_from_slice(&0xE8A1_0005u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(imports[0].op_count(), 1);
        let layout = imports[0].memory_effect_layout();
        assert!(layout.is_write_effect());
        assert!(!layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(1));
        assert_eq!(layout.destination_base_register_index(), Some(1));
        assert_eq!(layout.data_register_mask(), (1u16 << 0) | (1u16 << 2));
        assert_eq!(layout.ordered_data_register_index(0), Some(0));
        assert_eq!(layout.ordered_data_register_index(1), Some(2));
        assert_eq!(layout.access_byte_width(), 4);
        assert_eq!(layout.transfer_count(), 2);
        assert!(layout.block_transfer_increments_address());
        assert!(!layout.block_transfer_pre_indexes());
        assert!(layout.block_transfer_writes_back());
    }

    #[test]
    fn startup_analysis_imports_arm_load_multiple_base_in_list_without_writeback() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..4].copy_from_slice(&0xE890_000Fu32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xEAFF_FFFEu32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::BlockMemory);
        assert_eq!(imports[0].op_count(), 1);
        let layout = imports[0].memory_effect_layout();
        assert!(layout.is_read_effect());
        assert!(!layout.is_write_effect());
        assert_eq!(layout.source_base_register_index(), Some(0));
        assert_eq!(layout.destination_base_register_index(), Some(0));
        assert_eq!(layout.data_register_mask(), (1u16 << 0) | (1u16 << 1) | (1u16 << 2) | (1u16 << 3));
        assert_eq!(layout.ordered_data_register_index(0), Some(0));
        assert_eq!(layout.ordered_data_register_index(1), Some(1));
        assert_eq!(layout.ordered_data_register_index(2), Some(2));
        assert_eq!(layout.ordered_data_register_index(3), Some(3));
        assert_eq!(layout.access_byte_width(), 4);
        assert_eq!(layout.transfer_count(), 4);
        assert!(layout.block_transfer_increments_address());
        assert!(!layout.block_transfer_pre_indexes());
        assert!(!layout.block_transfer_writes_back());
    }

    #[test]
    fn startup_analysis_imports_static_prepared_arm_direct_memory_prefix_before_terminal_unconditional_branch() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..4].copy_from_slice(&0xE592_1004u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xEAFF_FFFDu32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(imports[0].op_count(), 1);
        let layout = imports[0].memory_effect_layout();
        assert!(layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.data_register_index(), Some(1));
        assert_eq!(layout.access_byte_width(), 4);
        assert_eq!(layout.source_start_offset(), 4);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::UnconditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xEAFF_FFFD);
        assert_eq!(exit_contract.fallthrough_program_counter(), 0);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 8);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_arm_direct_memory_prefix_before_terminal_conditional_branch() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..4].copy_from_slice(&0xE592_1004u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0x1AFF_FFFDu32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(imports[0].op_count(), 1);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0x1AFF_FFFD);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 16);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 8);
    }

    #[test]
    fn startup_analysis_imports_generic_multi_direct_memory_prefixes() {
        let mut rom_bytes = vec![0u8; 6];
        rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x6893u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(imports[0].op_count(), 3);
        assert!(!imports[0].memory_effect_layout().is_known());
    }

    #[test]
    fn startup_analysis_imports_generic_multi_arm_direct_memory_prefixes() {
        let mut rom_bytes = vec![0u8; 12];
        rom_bytes[0..4].copy_from_slice(&0xE592_1004u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE592_3008u32.to_le_bytes());
        rom_bytes[8..12].copy_from_slice(&0xE1A0_0000u32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Arm)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(imports[0].op_count(), 3);
        assert!(!imports[0].memory_effect_layout().is_known());
    }

    #[test]
    fn startup_analysis_imports_generic_multi_arm_halfword_direct_memory_prefixes() {
        let mut rom_bytes = vec![0u8; 12];
        rom_bytes[0..4].copy_from_slice(&0xE1D2_10B4u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE1C2_30B8u32.to_le_bytes());
        rom_bytes[8..12].copy_from_slice(&0xE1A0_0000u32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Arm)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(imports[0].op_count(), 3);
        assert!(!imports[0].memory_effect_layout().is_known());
    }

    #[test]
    fn startup_analysis_imports_static_prepared_arm_register_prefix_direct_memory_entry() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..4].copy_from_slice(&0xE282_2004u32.to_le_bytes());
        rom_bytes[4..8].copy_from_slice(&0xE592_1000u32.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.execution_mode() == ArmExecutionMode::Arm)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Arm);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(imports[0].op_count(), 2);
        let layout = imports[0].memory_effect_layout();
        assert!(layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.data_register_index(), Some(1));
        assert_eq!(layout.access_byte_width(), 4);
        assert_eq!(layout.source_start_offset(), 0);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_direct_memory_prefix_before_terminal_branch() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x8810u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0x4301u16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0xD9FBu16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(imports[0].op_count(), 3);
        let layout = imports[0].memory_effect_layout();
        assert!(layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.data_register_index(), Some(0));
        assert_eq!(layout.access_byte_width(), 2);
        assert_eq!(layout.source_start_offset(), 0);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 6);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xD9FB);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 12);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
    }

    #[test]
    fn startup_analysis_imports_hot_thumb_direct_memory_poll_loop_without_terminal_body_op() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32
                    && entry_import.execution_mode() == ArmExecutionMode::Thumb
                    && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::DirectMemory
            })
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].op_count(), 2);
        let layout = imports[0].memory_effect_layout();
        assert!(layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(3));
        assert_eq!(layout.data_register_index(), Some(0));
        assert_eq!(layout.access_byte_width(), 2);
        assert_eq!(layout.source_start_offset(), 0);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xD1FC);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 10);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
    }

    #[test]
    fn startup_analysis_imports_hot_mixed_thumb_direct_memory_loop_body_as_one_prepared_block() {
        let mut rom_bytes = vec![0u8; 24];
        rom_bytes[0..2].copy_from_slice(&0x0449u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x8810u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0x4030u16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x0C09u16.to_le_bytes());
        rom_bytes[8..10].copy_from_slice(&0x4301u16.to_le_bytes());
        rom_bytes[10..12].copy_from_slice(&0x3202u16.to_le_bytes());
        rom_bytes[12..14].copy_from_slice(&0x1C58u16.to_le_bytes());
        rom_bytes[14..16].copy_from_slice(&0x0600u16.to_le_bytes());
        rom_bytes[16..18].copy_from_slice(&0x0E03u16.to_le_bytes());
        rom_bytes[18..20].copy_from_slice(&0x2B0Fu16.to_le_bytes());
        rom_bytes[20..22].copy_from_slice(&0xD9F4u16.to_le_bytes());
        rom_bytes[22..24].copy_from_slice(&0x8029u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports: Vec<_> = analysis
            .static_prepared_block_memory_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32
                    && entry_import.execution_mode() == ArmExecutionMode::Thumb
                    && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::DirectMemory
            })
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].op_count(), 10);
        let layout = imports[0].memory_effect_layout();
        assert!(layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.data_register_index(), Some(0));
        assert_eq!(layout.access_byte_width(), 2);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 20);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xD9F4);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 26);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);

        let tail_import = analysis
            .static_prepared_register_entry_imports()
            .iter()
            .find(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 6 && entry_import.execution_mode() == ArmExecutionMode::Thumb
            })
            .copied()
            .expect("expected register-tail prepared entry inside hot mixed block");
        assert_eq!(tail_import.op_count(), 7);
        let tail_exit_contract = tail_import.exit_contract();
        assert_eq!(tail_exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(tail_exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 20);
        assert_eq!(tail_exit_contract.terminal_opcode_bits(), 0xD9F4);
        assert_eq!(tail_exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 26);
        assert_eq!(tail_exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
    }

    #[test]
    fn startup_analysis_imports_seeded_hot_thumb_register_tail_with_terminal_branch() {
        let mut rom_bytes = vec![0u8; 24];
        rom_bytes[0..2].copy_from_slice(&0x0449u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x8810u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0x4030u16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x0C09u16.to_le_bytes());
        rom_bytes[8..10].copy_from_slice(&0x4301u16.to_le_bytes());
        rom_bytes[10..12].copy_from_slice(&0x3202u16.to_le_bytes());
        rom_bytes[12..14].copy_from_slice(&0x1C58u16.to_le_bytes());
        rom_bytes[14..16].copy_from_slice(&0x0600u16.to_le_bytes());
        rom_bytes[16..18].copy_from_slice(&0x0E03u16.to_le_bytes());
        rom_bytes[18..20].copy_from_slice(&0x2B0Fu16.to_le_bytes());
        rom_bytes[20..22].copy_from_slice(&0xD9F4u16.to_le_bytes());
        rom_bytes[22..24].copy_from_slice(&0x8029u16.to_le_bytes());

        let tail_address = GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 6;
        let analysis = build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(&rom_bytes, Some(rom_bytes.len()), &[], &[tail_address]);
        let imports: Vec<_> = analysis
            .static_prepared_register_entry_imports()
            .iter()
            .copied()
            .filter(|entry_import| entry_import.instruction_address() == tail_address as u32 && entry_import.execution_mode() == ArmExecutionMode::Thumb)
            .collect();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].op_count(), 7);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 20);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xD9F4);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 26);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_direct_memory_prefix_before_terminal_unconditional_branch() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..2].copy_from_slice(&0x2101u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x8810u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0x4301u16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0xE7FCu16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 2);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(imports[0].op_count(), 2);
        let layout = imports[0].memory_effect_layout();
        assert!(layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.data_register_index(), Some(0));
        assert_eq!(layout.access_byte_width(), 2);
        assert_eq!(layout.source_start_offset(), 0);
        let exit_contract = imports[0].exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::UnconditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 6);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xE7FC);
        assert_eq!(exit_contract.fallthrough_program_counter(), 0);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 6);
    }

    #[test]
    fn startup_analysis_imports_static_prepared_direct_memory_prefix_when_suffix_is_too_long() {
        let mut rom_bytes = vec![0u8; 40];
        rom_bytes[0..2].copy_from_slice(&0x1C00u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x6851u16.to_le_bytes());
        for byte_offset in (4..rom_bytes.len()).step_by(2) {
            rom_bytes[byte_offset..byte_offset + 2].copy_from_slice(&0x1C00u16.to_le_bytes());
        }

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));
        let imports = analysis.static_prepared_block_memory_entry_imports();

        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(imports[0].execution_mode(), ArmExecutionMode::Thumb);
        assert_eq!(imports[0].kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(imports[0].op_count(), 20);
        let layout = imports[0].memory_effect_layout();
        assert!(layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.data_register_index(), Some(1));
        assert_eq!(layout.access_byte_width(), 4);
        assert_eq!(layout.source_start_offset(), 4);
    }

    #[test]
    fn seeded_startup_analysis_fuses_split_direct_memory_with_adjacent_register_suffix() {
        let mut rom_bytes = vec![0u8; 6];
        rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x3101u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0x1C00u16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
            &rom_bytes,
            Some(rom_bytes.len()),
            &[],
            &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2],
        );
        let imports = analysis.static_prepared_block_memory_entry_imports();

        let direct_memory_import = imports
            .iter()
            .copied()
            .find(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32
                    && entry_import.execution_mode() == ArmExecutionMode::Thumb
                    && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::DirectMemory
            })
            .expect("seeded split DirectMemory block should fuse the adjacent register-only suffix");
        assert_eq!(direct_memory_import.op_count(), 3);
        let layout = direct_memory_import.memory_effect_layout();
        assert!(layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.data_register_index(), Some(1));
        assert_eq!(layout.access_byte_width(), 4);
        assert_eq!(layout.source_start_offset(), 4);
        let exit_contract = direct_memory_import.exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::StaticFallthrough);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 10);
    }

    #[test]
    fn seeded_startup_analysis_fuses_split_direct_memory_with_terminal_register_suffix() {
        let mut rom_bytes = vec![0u8; 6];
        rom_bytes[0..2].copy_from_slice(&0x6851u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x3101u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FDu16.to_le_bytes());

        let analysis = build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(
            &rom_bytes,
            Some(rom_bytes.len()),
            &[],
            &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2],
        );
        let imports = analysis.static_prepared_block_memory_entry_imports();

        let direct_memory_import = imports
            .iter()
            .copied()
            .find(|entry_import| {
                entry_import.instruction_address() == GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32
                    && entry_import.execution_mode() == ArmExecutionMode::Thumb
                    && entry_import.kind() == EffectGraphPreparedMemoryEntryKind::DirectMemory
            })
            .expect("seeded split DirectMemory block should fuse the adjacent terminal register suffix");
        assert_eq!(direct_memory_import.op_count(), 2);
        let layout = direct_memory_import.memory_effect_layout();
        assert!(layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.data_register_index(), Some(1));
        assert_eq!(layout.access_byte_width(), 4);
        assert_eq!(layout.source_start_offset(), 4);
        let exit_contract = direct_memory_import.exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xD1FD);
    }

    #[test]
    fn seed_addresses_split_startup_analysis_blocks_for_live_pc_refinement() {
        let rom_bytes = vec![0u8; 16];
        let unseeded_analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, None);
        let seeded_analysis =
            build_runtime_gba_effect_graph_startup_analysis_with_seed_addresses(&rom_bytes, None, &[], &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2]);

        assert!(
            unseeded_analysis
                .summary_for_entry(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2, EffectInstructionSet::ARM7TDMI_THUMB)
                .is_none()
        );
        assert!(
            seeded_analysis
                .summary_for_entry(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 2, EffectInstructionSet::ARM7TDMI_THUMB)
                .is_some()
        );
    }

    #[test]
    fn seeded_startup_analysis_scans_only_seeded_windows() {
        let rom_bytes = vec![0u8; 512];

        let analysis =
            build_runtime_gba_effect_graph_seeded_startup_analysis_from_seed_addresses(&rom_bytes, None, &[], &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 128]);

        assert_eq!(analysis.build_range_stats().arm_range_count(), 0);
        assert_eq!(analysis.build_range_stats().thumb_range_count(), 0);
        assert_eq!(analysis.build_range_stats().arm_seeded_range_count(), 0);
        assert_eq!(analysis.build_range_stats().thumb_seeded_range_count(), 1);
        assert!(analysis.thumb_linear_summary().instruction_count() <= 64);
        assert!(
            analysis
                .summary_for_entry(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 128, EffectInstructionSet::ARM7TDMI_THUMB)
                .is_some()
        );
        assert!(
            analysis
                .summary_for_entry(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, EffectInstructionSet::ARM7TDMI_THUMB)
                .is_none()
        );
    }
}
