use common_types::ScratchVec;
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_pipeline::{
    EffectGraphAuditBuildScratch, EffectGraphPipelinePartitioning, build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch,
    build_effect_graph_summary_bundle_from_blocks_with_partitioning,
};
use emulation_common_effect_graph_representations::{
    EffectGraphAuditSummary, EffectGraphBlock, EffectGraphBuildReport, EffectGraphEdge, EffectGraphEdgeKind, EffectGraphExecutableRegion,
    EffectGraphExecutableRegionMutability, EffectGraphExecutionSnapshot, EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts,
    EffectGraphMemoryEffectKind, EffectGraphMemoryEffectLayout, EffectGraphMemoryEffectPattern, EffectGraphMemoryOperandShape, EffectGraphNormalizedRegion,
    EffectGraphPreparedExitContract, EffectGraphPreparedMemoryEntryKind, EffectGraphPreparedSummaryBundle, EffectGraphSummaryBundle, EffectGraphSummaryHandle,
    EffectGraphSummaryRecord, EffectInstructionSet,
};
use emulation_gba_machine::{
    GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport,
};
use rayon::prelude::*;
use std::time::{Duration, Instant};

pub const GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS: u64 = 0x0800_0000;
const GBA_EFFECT_GRAPH_ROM_REGION_GENERATION: u64 = 0;
const GBA_EFFECT_GRAPH_STARTUP_BUNDLE_GENERATION: u64 = 1;
const GBA_EFFECT_GRAPH_REFINED_BUNDLE_GENERATION: u64 = 2;
const GBA_EFFECT_GRAPH_REFINEMENT_MAX_INSTRUCTIONS_PER_SEED: usize = 64;
const GBA_EFFECT_GRAPH_ANALYSIS_RANGE_TARGET_BYTES: usize = 16 * 1024;
const GBA_EFFECT_GRAPH_SUMMARY_RANGE_TARGET_BLOCKS: usize = 1024;
const GBA_EFFECT_GRAPH_IMPORT_RANGE_TARGET_BLOCKS: usize = 1024;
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

const fn gba_effect_graph_independent_range_partitioning() -> EffectGraphPipelinePartitioning {
    EffectGraphPipelinePartitioning::new(1, GBA_EFFECT_GRAPH_PARALLEL_MIN_RANGES)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphBuildRangeStats {
    arm_range_count: usize,
    thumb_range_count: usize,
    arm_seeded_range_count: usize,
    thumb_seeded_range_count: usize,
    bytes_per_range: usize,
}

impl RuntimeGbaEffectGraphBuildRangeStats {
    const fn new(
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
    audit_elapsed_nanoseconds: u64,
    summary_elapsed_nanoseconds: u64,
    import_elapsed_nanoseconds: u64,
}

impl RuntimeGbaEffectGraphBuildPhaseStats {
    const fn new(
        total_elapsed_nanoseconds: u64,
        audit_elapsed_nanoseconds: u64,
        summary_elapsed_nanoseconds: u64,
        import_elapsed_nanoseconds: u64,
    ) -> Self {
        Self {
            total_elapsed_nanoseconds,
            audit_elapsed_nanoseconds,
            summary_elapsed_nanoseconds,
            import_elapsed_nanoseconds,
        }
    }

    pub const fn total_elapsed_nanoseconds(self) -> u64 {
        self.total_elapsed_nanoseconds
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
struct RuntimeGbaEffectGraphAnalysisRange {
    start_byte_offset: usize,
    end_byte_offset: usize,
}

impl RuntimeGbaEffectGraphAnalysisRange {
    const fn new(
        start_byte_offset: usize,
        end_byte_offset: usize,
    ) -> Self {
        Self {
            start_byte_offset,
            end_byte_offset,
        }
    }

    const fn start_byte_offset(self) -> usize {
        self.start_byte_offset
    }

    const fn end_byte_offset(self) -> usize {
        self.end_byte_offset
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct RuntimeGbaEffectGraphInstructionFactWorkRange {
    instruction_set: EffectInstructionSet,
    range: RuntimeGbaEffectGraphAnalysisRange,
    instruction_byte_len: usize,
}

impl RuntimeGbaEffectGraphInstructionFactWorkRange {
    const fn new(
        instruction_set: EffectInstructionSet,
        range: RuntimeGbaEffectGraphAnalysisRange,
        instruction_byte_len: usize,
    ) -> Self {
        Self {
            instruction_set,
            range,
            instruction_byte_len,
        }
    }
}

#[derive(Debug, Default)]
struct RuntimeGbaEffectGraphAnalysisRangeScratch {
    arm_ranges: ScratchVec<RuntimeGbaEffectGraphAnalysisRange>,
    thumb_ranges: ScratchVec<RuntimeGbaEffectGraphAnalysisRange>,
    instruction_fact_work_ranges: ScratchVec<RuntimeGbaEffectGraphInstructionFactWorkRange>,
}

impl RuntimeGbaEffectGraphAnalysisRangeScratch {
    fn reset_linear(
        &mut self,
        rom_region: EffectGraphExecutableRegion<'_>,
    ) {
        collect_linear_instruction_ranges_into_scratch(rom_region, 4, &mut self.arm_ranges);
        collect_linear_instruction_ranges_into_scratch(rom_region, 2, &mut self.thumb_ranges);
        self.reset_instruction_fact_work_ranges();
    }

    fn reset_seeded(
        &mut self,
        rom_region: EffectGraphExecutableRegion<'_>,
        arm_seed_block_start_addresses: &[u64],
        thumb_seed_block_start_addresses: &[u64],
    ) {
        collect_seeded_instruction_ranges_into_scratch(rom_region, arm_seed_block_start_addresses, 4, &mut self.arm_ranges);
        collect_seeded_instruction_ranges_into_scratch(rom_region, thumb_seed_block_start_addresses, 2, &mut self.thumb_ranges);
        self.reset_instruction_fact_work_ranges();
    }

    fn reset_instruction_fact_work_ranges(&mut self) {
        self.instruction_fact_work_ranges
            .reset_with_min_capacity(self.arm_ranges.len().saturating_add(self.thumb_ranges.len()));
        for range in self.arm_ranges.as_slice() {
            self.instruction_fact_work_ranges
                .push(RuntimeGbaEffectGraphInstructionFactWorkRange::new(
                    EffectInstructionSet::ARM7TDMI_ARM,
                    *range,
                    4,
                ));
        }
        for range in self.thumb_ranges.as_slice() {
            self.instruction_fact_work_ranges
                .push(RuntimeGbaEffectGraphInstructionFactWorkRange::new(
                    EffectInstructionSet::ARM7TDMI_THUMB,
                    *range,
                    2,
                ));
        }
    }

    fn instruction_fact_work_ranges(&self) -> &[RuntimeGbaEffectGraphInstructionFactWorkRange] {
        self.instruction_fact_work_ranges.as_slice()
    }
}

#[derive(Debug, Default)]
struct RuntimeGbaEffectGraphStartupBuildScratch {
    ranges: RuntimeGbaEffectGraphAnalysisRangeScratch,
    instruction_facts: RuntimeGbaEffectGraphInstructionFactScratch,
    arm_audit: EffectGraphAuditBuildScratch,
    thumb_audit: EffectGraphAuditBuildScratch,
    imports: RuntimeGbaEffectGraphPreparedImportScratch,
}

#[derive(Debug)]
struct RuntimeGbaEffectGraphInstructionFactOutput {
    instruction_set: EffectInstructionSet,
    facts: Vec<EffectGraphInstructionFacts>,
}

impl RuntimeGbaEffectGraphInstructionFactOutput {
    const fn new(
        instruction_set: EffectInstructionSet,
        facts: Vec<EffectGraphInstructionFacts>,
    ) -> Self {
        Self { instruction_set, facts }
    }
}

#[derive(Debug, Default)]
struct RuntimeGbaEffectGraphInstructionFactOutputShards {
    shards: Vec<RuntimeGbaEffectGraphInstructionFactOutput>,
    arm_fact_count: usize,
    thumb_fact_count: usize,
}

impl RuntimeGbaEffectGraphInstructionFactOutputShards {
    fn from_shards(shards: Vec<RuntimeGbaEffectGraphInstructionFactOutput>) -> Self {
        let mut arm_fact_count = 0usize;
        let mut thumb_fact_count = 0usize;
        for shard in &shards {
            match shard.instruction_set {
                EffectInstructionSet::ARM7TDMI_ARM => {
                    arm_fact_count = arm_fact_count.saturating_add(shard.facts.len());
                }
                EffectInstructionSet::ARM7TDMI_THUMB => {
                    thumb_fact_count = thumb_fact_count.saturating_add(shard.facts.len());
                }
                _ => {}
            }
        }

        Self {
            shards,
            arm_fact_count,
            thumb_fact_count,
        }
    }
}

#[derive(Debug, Default)]
struct RuntimeGbaEffectGraphInstructionFactScratch {
    arm_facts: ScratchVec<EffectGraphInstructionFacts>,
    thumb_facts: ScratchVec<EffectGraphInstructionFacts>,
}

impl RuntimeGbaEffectGraphInstructionFactScratch {
    fn reset_for_work_ranges(
        &mut self,
        work_ranges: &[RuntimeGbaEffectGraphInstructionFactWorkRange],
        seeded: bool,
    ) {
        let arm_capacity = estimated_instruction_fact_count(work_ranges, EffectInstructionSet::ARM7TDMI_ARM, seeded);
        let thumb_capacity = estimated_instruction_fact_count(work_ranges, EffectInstructionSet::ARM7TDMI_THUMB, seeded);
        self.arm_facts.reset_with_min_capacity(arm_capacity);
        self.thumb_facts.reset_with_min_capacity(thumb_capacity);
    }

    fn reset_for_fact_counts(
        &mut self,
        arm_fact_count: usize,
        thumb_fact_count: usize,
    ) {
        self.arm_facts.reset_with_min_capacity(arm_fact_count);
        self.thumb_facts.reset_with_min_capacity(thumb_fact_count);
    }

    fn append_output(
        &mut self,
        mut output: RuntimeGbaEffectGraphInstructionFactOutput,
    ) {
        match output.instruction_set {
            EffectInstructionSet::ARM7TDMI_ARM => {
                for fact in output.facts.drain(..) {
                    self.arm_facts.push(fact);
                }
            }
            EffectInstructionSet::ARM7TDMI_THUMB => {
                for fact in output.facts.drain(..) {
                    self.thumb_facts.push(fact);
                }
            }
            _ => {}
        }
    }

    fn append_output_shards(
        &mut self,
        output_shards: RuntimeGbaEffectGraphInstructionFactOutputShards,
    ) {
        self.reset_for_fact_counts(output_shards.arm_fact_count, output_shards.thumb_fact_count);
        for shard in output_shards.shards {
            self.append_output(shard);
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphPreparedEntryImportShard {
    static_prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
    static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RuntimeGbaEffectGraphPreparedEntryImportShards {
    shards: Vec<RuntimeGbaEffectGraphPreparedEntryImportShard>,
    static_prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
    static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
}

impl RuntimeGbaEffectGraphPreparedEntryImportShard {
    fn from_output(output: RuntimeGbaEffectGraphPreparedImportOutput) -> Self {
        Self {
            static_prepared_register_entry_imports: output.static_prepared_register_entry_imports,
            static_prepared_block_memory_entry_imports: output.static_prepared_block_memory_entry_imports,
        }
    }

    pub fn static_prepared_register_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedRegisterEntryImport] {
        &self.static_prepared_register_entry_imports
    }

    pub fn static_prepared_block_memory_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport] {
        &self.static_prepared_block_memory_entry_imports
    }

    pub fn is_empty(&self) -> bool {
        self.static_prepared_register_entry_imports.is_empty() && self.static_prepared_block_memory_entry_imports.is_empty()
    }
}

impl RuntimeGbaEffectGraphPreparedEntryImportShards {
    fn from_raw_outputs(
        raw_outputs: Vec<RuntimeGbaEffectGraphPreparedImportOutput>,
        expected_register_count: usize,
        expected_block_memory_count: usize,
        scratch: &mut RuntimeGbaEffectGraphPreparedImportScratch,
    ) -> Self {
        scratch.reset(expected_register_count, expected_block_memory_count);
        for output in &raw_outputs {
            scratch.append_copy(output);
        }
        let merged_output = scratch.freeze_merged();
        let shards = raw_outputs
            .into_iter()
            .map(RuntimeGbaEffectGraphPreparedEntryImportShard::from_output)
            .filter(|shard| !shard.is_empty())
            .collect();

        Self {
            shards,
            static_prepared_register_entry_imports: merged_output.static_prepared_register_entry_imports,
            static_prepared_block_memory_entry_imports: merged_output.static_prepared_block_memory_entry_imports,
        }
    }

    pub fn shards(&self) -> &[RuntimeGbaEffectGraphPreparedEntryImportShard] {
        &self.shards
    }

    pub fn static_prepared_register_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedRegisterEntryImport] {
        &self.static_prepared_register_entry_imports
    }

    pub fn static_prepared_block_memory_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport] {
        &self.static_prepared_block_memory_entry_imports
    }
}

#[derive(Clone, Debug, Default)]
struct RuntimeGbaEffectGraphPreparedImportOutput {
    static_prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
    static_prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
}

#[derive(Debug, Default)]
struct RuntimeGbaEffectGraphPreparedImportScratch {
    static_prepared_register_entry_imports: ScratchVec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
    static_prepared_block_memory_entry_imports: ScratchVec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
}

impl RuntimeGbaEffectGraphPreparedImportScratch {
    fn reset(
        &mut self,
        expected_register_count: usize,
        expected_block_memory_count: usize,
    ) {
        self.static_prepared_register_entry_imports
            .reset_with_min_capacity(expected_register_count);
        self.static_prepared_block_memory_entry_imports
            .reset_with_min_capacity(expected_block_memory_count);
    }

    fn append_copy(
        &mut self,
        output: &RuntimeGbaEffectGraphPreparedImportOutput,
    ) {
        for entry_import in output.static_prepared_register_entry_imports.iter().copied() {
            self.static_prepared_register_entry_imports.push(entry_import);
        }
        for entry_import in output
            .static_prepared_block_memory_entry_imports
            .iter()
            .copied()
        {
            self.static_prepared_block_memory_entry_imports
                .push(entry_import);
        }
    }

    fn freeze_merged(&mut self) -> RuntimeGbaEffectGraphPreparedImportOutput {
        merge_static_prepared_register_entry_imports_in_scratch(&mut self.static_prepared_register_entry_imports);
        merge_static_prepared_block_memory_entry_imports_in_scratch(&mut self.static_prepared_block_memory_entry_imports);

        RuntimeGbaEffectGraphPreparedImportOutput {
            static_prepared_register_entry_imports: self.static_prepared_register_entry_imports.as_slice().to_vec(),
            static_prepared_block_memory_entry_imports: self
                .static_prepared_block_memory_entry_imports
                .as_slice()
                .to_vec(),
        }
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

#[derive(Clone, Debug)]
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
    static_prepared_entry_imports: RuntimeGbaEffectGraphPreparedEntryImportShards,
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

    pub fn static_prepared_register_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedRegisterEntryImport] {
        self.static_prepared_entry_imports
            .static_prepared_register_entry_imports()
    }

    pub fn static_prepared_block_memory_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport] {
        self.static_prepared_entry_imports
            .static_prepared_block_memory_entry_imports()
    }

    pub fn static_prepared_entry_import_shards(&self) -> &[RuntimeGbaEffectGraphPreparedEntryImportShard] {
        self.static_prepared_entry_imports.shards()
    }

    pub fn static_prepared_entry_imports(&self) -> &RuntimeGbaEffectGraphPreparedEntryImportShards {
        &self.static_prepared_entry_imports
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
    let (arm_report, thumb_report) =
        build_linear_audit_reports(rom_region, arm_seed_block_start_addresses, thumb_seed_block_start_addresses, &mut build_scratch);
    let audit_elapsed_nanoseconds = saturating_nanoseconds(audit_started_at.elapsed());
    let summary_started_at = Instant::now();
    let (arm_bundle, thumb_bundle) = build_summary_bundles(&execution_snapshot, &arm_report, &thumb_report, GBA_EFFECT_GRAPH_STARTUP_BUNDLE_GENERATION);
    let summary_elapsed_nanoseconds = saturating_nanoseconds(summary_started_at.elapsed());
    let arm_linear_prepared_bundle = EffectGraphPreparedSummaryBundle::new(arm_bundle);
    let thumb_linear_prepared_bundle = EffectGraphPreparedSummaryBundle::new(thumb_bundle);
    let arm_bundle_stats = bundle_stats(&arm_linear_prepared_bundle, &execution_snapshot);
    let thumb_bundle_stats = bundle_stats(&thumb_linear_prepared_bundle, &execution_snapshot);
    let import_started_at = Instant::now();
    let prepared_imports = static_prepared_entry_imports_from_reports(rom_region, &arm_report, &thumb_report, &mut build_scratch);
    let import_elapsed_nanoseconds = saturating_nanoseconds(import_started_at.elapsed());
    let build_phase_stats = RuntimeGbaEffectGraphBuildPhaseStats::new(
        saturating_nanoseconds(build_started_at.elapsed()),
        audit_elapsed_nanoseconds,
        summary_elapsed_nanoseconds,
        import_elapsed_nanoseconds,
    );

    RuntimeGbaEffectGraphStartupAnalysis {
        audited_byte_count,
        build_range_stats,
        build_phase_stats,
        arm_linear_summary: arm_report.summary().clone(),
        arm_linear_prepared_bundle,
        arm_linear_bundle_stats: arm_bundle_stats,
        thumb_linear_summary: thumb_report.summary().clone(),
        thumb_linear_prepared_bundle,
        thumb_linear_bundle_stats: thumb_bundle_stats,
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
    let (arm_report, thumb_report) =
        build_seeded_audit_reports(rom_region, arm_seed_block_start_addresses, thumb_seed_block_start_addresses, &mut build_scratch);
    let audit_elapsed_nanoseconds = saturating_nanoseconds(audit_started_at.elapsed());
    let summary_started_at = Instant::now();
    let (arm_bundle, thumb_bundle) = build_summary_bundles(&execution_snapshot, &arm_report, &thumb_report, GBA_EFFECT_GRAPH_REFINED_BUNDLE_GENERATION);
    let summary_elapsed_nanoseconds = saturating_nanoseconds(summary_started_at.elapsed());
    let arm_linear_prepared_bundle = EffectGraphPreparedSummaryBundle::new(arm_bundle);
    let thumb_linear_prepared_bundle = EffectGraphPreparedSummaryBundle::new(thumb_bundle);
    let arm_bundle_stats = bundle_stats(&arm_linear_prepared_bundle, &execution_snapshot);
    let thumb_bundle_stats = bundle_stats(&thumb_linear_prepared_bundle, &execution_snapshot);
    let import_started_at = Instant::now();
    let prepared_imports =
        static_seeded_prepared_entry_imports_from_reports(rom_region, &arm_report, &thumb_report, thumb_seed_block_start_addresses, &mut build_scratch);
    let import_elapsed_nanoseconds = saturating_nanoseconds(import_started_at.elapsed());
    let build_phase_stats = RuntimeGbaEffectGraphBuildPhaseStats::new(
        saturating_nanoseconds(build_started_at.elapsed()),
        audit_elapsed_nanoseconds,
        summary_elapsed_nanoseconds,
        import_elapsed_nanoseconds,
    );

    RuntimeGbaEffectGraphStartupAnalysis {
        audited_byte_count,
        build_range_stats,
        build_phase_stats,
        arm_linear_summary: arm_report.summary().clone(),
        arm_linear_prepared_bundle,
        arm_linear_bundle_stats: arm_bundle_stats,
        thumb_linear_summary: thumb_report.summary().clone(),
        thumb_linear_prepared_bundle,
        thumb_linear_bundle_stats: thumb_bundle_stats,
        static_prepared_entry_imports: prepared_imports,
    }
}

fn build_linear_audit_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_seed_block_start_addresses: &[u64],
    thumb_seed_block_start_addresses: &[u64],
    build_scratch: &mut RuntimeGbaEffectGraphStartupBuildScratch,
) -> (EffectGraphBuildReport, EffectGraphBuildReport) {
    build_scratch.ranges.reset_linear(rom_region);
    collect_parallel_instruction_fact_sets_into_scratch(rom_region, &build_scratch.ranges, false, &mut build_scratch.instruction_facts);
    let arm_instruction_facts = &mut build_scratch.instruction_facts.arm_facts;
    let thumb_instruction_facts = &mut build_scratch.instruction_facts.thumb_facts;
    let arm_audit_scratch = &mut build_scratch.arm_audit;
    let thumb_audit_scratch = &mut build_scratch.thumb_audit;
    rayon::join(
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
    )
}

fn build_seeded_audit_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_seed_block_start_addresses: &[u64],
    thumb_seed_block_start_addresses: &[u64],
    build_scratch: &mut RuntimeGbaEffectGraphStartupBuildScratch,
) -> (EffectGraphBuildReport, EffectGraphBuildReport) {
    build_scratch
        .ranges
        .reset_seeded(rom_region, arm_seed_block_start_addresses, thumb_seed_block_start_addresses);
    collect_parallel_instruction_fact_sets_into_scratch(rom_region, &build_scratch.ranges, true, &mut build_scratch.instruction_facts);
    let arm_instruction_facts = &mut build_scratch.instruction_facts.arm_facts;
    let thumb_instruction_facts = &mut build_scratch.instruction_facts.thumb_facts;
    let arm_audit_scratch = &mut build_scratch.arm_audit;
    let thumb_audit_scratch = &mut build_scratch.thumb_audit;
    rayon::join(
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
    )
}

fn build_summary_bundles(
    execution_snapshot: &EffectGraphExecutionSnapshot<'_>,
    arm_report: &EffectGraphBuildReport,
    thumb_report: &EffectGraphBuildReport,
    generation: u64,
) -> (EffectGraphSummaryBundle, EffectGraphSummaryBundle) {
    let partitioning = gba_effect_graph_summary_partitioning();
    rayon::join(
        || {
            build_effect_graph_summary_bundle_from_blocks_with_partitioning(
                execution_snapshot,
                arm_report,
                EffectInstructionSet::ARM7TDMI_ARM,
                generation,
                partitioning,
            )
        },
        || {
            build_effect_graph_summary_bundle_from_blocks_with_partitioning(
                execution_snapshot,
                thumb_report,
                EffectInstructionSet::ARM7TDMI_THUMB,
                generation,
                partitioning,
            )
        },
    )
}

fn empty_runtime_gba_effect_graph_startup_analysis(audited_byte_count: usize) -> RuntimeGbaEffectGraphStartupAnalysis {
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
        static_prepared_entry_imports: RuntimeGbaEffectGraphPreparedEntryImportShards::default(),
    }
}

fn static_prepared_entry_imports_from_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_report: &EffectGraphBuildReport,
    thumb_report: &EffectGraphBuildReport,
    build_scratch: &mut RuntimeGbaEffectGraphStartupBuildScratch,
) -> RuntimeGbaEffectGraphPreparedEntryImportShards {
    let expected_register_count = arm_report
        .summary()
        .straight_line_optimizable_block_count()
        .saturating_add(thumb_report.summary().straight_line_optimizable_block_count());
    let expected_block_memory_count = arm_report
        .summary()
        .memory_effect_block_count()
        .saturating_add(thumb_report.summary().memory_effect_block_count());
    let mut raw_outputs = collect_static_prepared_entry_imports_from_reports(rom_region, arm_report, thumb_report);
    raw_outputs.append(&mut collect_static_thumb_special_block_memory_entry_imports(
        rom_region,
        &mut build_scratch.ranges,
    ));
    RuntimeGbaEffectGraphPreparedEntryImportShards::from_raw_outputs(
        raw_outputs,
        expected_register_count,
        expected_block_memory_count,
        &mut build_scratch.imports,
    )
}

fn static_seeded_prepared_entry_imports_from_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_report: &EffectGraphBuildReport,
    thumb_report: &EffectGraphBuildReport,
    thumb_seed_block_start_addresses: &[u64],
    build_scratch: &mut RuntimeGbaEffectGraphStartupBuildScratch,
) -> RuntimeGbaEffectGraphPreparedEntryImportShards {
    let expected_register_count = arm_report
        .summary()
        .straight_line_optimizable_block_count()
        .saturating_add(thumb_report.summary().straight_line_optimizable_block_count());
    let expected_block_memory_count = arm_report
        .summary()
        .memory_effect_block_count()
        .saturating_add(thumb_report.summary().memory_effect_block_count())
        .saturating_add(thumb_seed_block_start_addresses.len().saturating_mul(2));
    let mut raw_outputs = collect_static_prepared_entry_imports_from_reports(rom_region, arm_report, thumb_report);
    raw_outputs.append(&mut collect_static_thumb_seeded_special_block_memory_entry_imports(
        rom_region,
        thumb_seed_block_start_addresses,
    ));
    RuntimeGbaEffectGraphPreparedEntryImportShards::from_raw_outputs(
        raw_outputs,
        expected_register_count,
        expected_block_memory_count,
        &mut build_scratch.imports,
    )
}

fn collect_static_prepared_entry_imports_from_reports(
    rom_region: EffectGraphExecutableRegion<'_>,
    arm_report: &EffectGraphBuildReport,
    thumb_report: &EffectGraphBuildReport,
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    let (mut arm_imports, mut thumb_imports) = rayon::join(
        || collect_static_prepared_entry_import_shards_from_report(rom_region, arm_report, emulation_arm_core::ArmExecutionMode::Arm),
        || collect_static_prepared_entry_import_shards_from_report(rom_region, thumb_report, emulation_arm_core::ArmExecutionMode::Thumb),
    );
    arm_imports.append(&mut thumb_imports);
    arm_imports
}

fn merge_static_prepared_register_entry_imports_in_scratch(scratch: &mut ScratchVec<GbaMachineArm7tdmiPreparedRegisterEntryImport>) {
    scratch.as_mut_slice().sort_by_key(|entry_import| {
        (
            entry_import.instruction_address(),
            execution_mode_rank(entry_import.execution_mode()),
            u16::MAX.saturating_sub(entry_import.op_count()),
        )
    });
    scratch.dedup_by(|left, right| left.instruction_address() == right.instruction_address() && left.execution_mode() == right.execution_mode());
}

fn collect_static_prepared_entry_import_shards_from_report(
    rom_region: EffectGraphExecutableRegion<'_>,
    report: &EffectGraphBuildReport,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    let blocks = report.blocks();
    let partitioning = gba_effect_graph_import_partitioning();
    if partitioning.should_run_parallel(blocks.len()) {
        return blocks
            .par_chunks(partitioning.target_items_per_partition())
            .map(|block_range| collect_static_prepared_entry_imports_from_blocks(rom_region, block_range, execution_mode))
            .collect();
    }

    vec![collect_static_prepared_entry_imports_from_blocks(
        rom_region,
        blocks,
        execution_mode,
    )]
}

fn collect_static_prepared_entry_imports_from_blocks(
    rom_region: EffectGraphExecutableRegion<'_>,
    blocks: &[EffectGraphBlock],
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> RuntimeGbaEffectGraphPreparedImportOutput {
    let mut imports = RuntimeGbaEffectGraphPreparedImportOutput::default();
    for block in blocks {
        if block.has_memory_effect() {
            if let Some(entry_import) = static_prepared_block_memory_entry_import_from_block(rom_region, block, execution_mode) {
                imports
                    .static_prepared_block_memory_entry_imports
                    .push(entry_import);
            }
            if let Some(entry_import) = static_prepared_register_prefix_entry_import_from_memory_block(rom_region, block, execution_mode) {
                imports
                    .static_prepared_register_entry_imports
                    .push(entry_import);
            }
            collect_static_prepared_register_suffix_entry_imports_from_memory_block_into_vec(
                rom_region,
                block,
                execution_mode,
                &mut imports.static_prepared_register_entry_imports,
            );
        } else if let Some(entry_import) = static_prepared_register_entry_import_from_block(rom_region, block, execution_mode) {
            imports
                .static_prepared_register_entry_imports
                .push(entry_import);
            collect_static_prepared_register_suffix_entry_imports_from_non_optimizable_register_block_into_vec(
                rom_region,
                block,
                execution_mode,
                &mut imports.static_prepared_register_entry_imports,
            );
        }
    }
    imports
}

fn static_prepared_register_entry_import_from_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiPreparedRegisterEntryImport> {
    if block.has_memory_effect() || (!block.is_straight_line_optimizable_candidate() && block.outgoing_edges().is_empty()) {
        return None;
    }
    let instruction_address = u32::try_from(block.start_address()).ok()?;
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    let instruction_count_from_entry = static_prepared_register_instruction_count_from_entry(block)?;
    let op_count = u16::try_from(instruction_count_from_entry).ok()?;
    let exit_contract = static_prepared_register_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width);
    Some(GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
        instruction_address,
        execution_mode,
        op_count,
        exit_contract,
    ))
}

fn collect_static_prepared_register_suffix_entry_imports_from_memory_block_into_vec(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    imports: &mut Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
) {
    for_each_static_prepared_register_suffix_entry_import_from_memory_block(rom_region, block, execution_mode, |entry_import| {
        imports.push(entry_import);
    });
}

fn static_prepared_register_prefix_entry_import_from_memory_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiPreparedRegisterEntryImport> {
    if !block.has_memory_effect() {
        return None;
    }
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    if instruction_width == 0 {
        return None;
    }
    let first_memory_effect_address = block.first_memory_effect_address()?;
    if first_memory_effect_address <= block.start_address() {
        return None;
    }
    let instruction_count_from_entry = usize::try_from(first_memory_effect_address.saturating_sub(block.start_address()) / instruction_width)
        .ok()?
        .min(GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT);
    let op_count = u16::try_from(instruction_count_from_entry).ok()?;
    if op_count == 0 {
        return None;
    }
    let instruction_address = u32::try_from(block.start_address()).ok()?;
    let exit_contract = static_prepared_register_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width);
    Some(GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
        instruction_address,
        execution_mode,
        op_count,
        exit_contract,
    ))
}

fn collect_static_prepared_register_suffix_entry_imports_from_non_optimizable_register_block_into_vec(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    imports: &mut Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
) {
    for_each_static_prepared_register_suffix_entry_import_from_non_optimizable_register_block(rom_region, block, execution_mode, |entry_import| {
        imports.push(entry_import);
    });
}

fn for_each_static_prepared_register_suffix_entry_import_from_non_optimizable_register_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    mut visit: impl FnMut(GbaMachineArm7tdmiPreparedRegisterEntryImport),
) {
    if block.has_memory_effect() || block.is_straight_line_optimizable_candidate() || block.outgoing_edges().is_empty() {
        return;
    }
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    if instruction_width == 0 {
        return;
    }
    let Some(body_end_address) = static_prepared_register_suffix_body_end_address(block, instruction_width) else {
        return;
    };
    let mut suffix_address = block.start_address().saturating_add(instruction_width);
    while suffix_address < body_end_address {
        let Some(op_count) = u16::try_from((body_end_address - suffix_address) / instruction_width).ok() else {
            break;
        };
        if op_count == 0 {
            break;
        }
        let Some(instruction_address) = u32::try_from(suffix_address).ok() else {
            break;
        };
        let exit_contract = static_prepared_register_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width);
        visit(GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
            instruction_address,
            execution_mode,
            op_count,
            exit_contract,
        ));
        suffix_address = suffix_address.saturating_add(instruction_width);
    }
}

fn for_each_static_prepared_register_suffix_entry_import_from_memory_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    mut visit: impl FnMut(GbaMachineArm7tdmiPreparedRegisterEntryImport),
) {
    let can_import_suffix = block.is_straight_line_optimizable_candidate() || !block.outgoing_edges().is_empty();
    if !can_import_suffix || !block.has_memory_effect() || block.memory_effect_pattern() != EffectGraphMemoryEffectPattern::GenericMemoryEffect {
        return;
    }
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    if instruction_width == 0 {
        return;
    }
    let Some(body_end_address) = static_prepared_register_suffix_body_end_address(block, instruction_width) else {
        return;
    };
    let Some(last_memory_effect_address) = static_prepared_last_memory_effect_address(rom_region, block, execution_mode, body_end_address) else {
        return;
    };
    let mut suffix_address = last_memory_effect_address.saturating_add(instruction_width);
    while suffix_address < body_end_address {
        let Some(op_count) = u16::try_from((body_end_address - suffix_address) / instruction_width).ok() else {
            break;
        };
        if op_count == 0 {
            break;
        }
        let Some(instruction_address) = u32::try_from(suffix_address).ok() else {
            break;
        };
        let exit_contract = static_prepared_register_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width);
        visit(GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
            instruction_address,
            execution_mode,
            op_count,
            exit_contract,
        ));
        suffix_address = suffix_address.saturating_add(instruction_width);
    }
}

fn static_prepared_register_suffix_body_end_address(
    block: &EffectGraphBlock,
    instruction_width: u64,
) -> Option<u64> {
    if block.outgoing_edges().is_empty() {
        return Some(block.end_address_exclusive());
    }
    block.end_address_exclusive().checked_sub(instruction_width)
}

fn static_prepared_last_memory_effect_address(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    body_end_address: u64,
) -> Option<u64> {
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    let mut address = block.start_address();
    let mut last_memory_effect_address = None;
    while address < body_end_address {
        let has_memory_effect = match execution_mode {
            emulation_arm_core::ArmExecutionMode::Arm => arm_opcode_bits_at_address(rom_region, address)
                .map(|opcode_bits| {
                    classify_arm_instruction(address, opcode_bits)
                        .memory_effect_kind()
                        .is_memory_effect()
                })
                .unwrap_or(false),
            emulation_arm_core::ArmExecutionMode::Thumb => thumb_opcode_bits_at_address(rom_region, address)
                .map(|opcode_bits| {
                    classify_thumb_instruction(address, opcode_bits)
                        .memory_effect_kind()
                        .is_memory_effect()
                })
                .unwrap_or(false),
        };
        if has_memory_effect {
            last_memory_effect_address = Some(address);
        }
        address = address.saturating_add(instruction_width);
    }
    last_memory_effect_address
}

fn static_prepared_register_instruction_count_from_entry(block: &EffectGraphBlock) -> Option<usize> {
    let mut instruction_count_from_entry = block.instruction_count();
    if !block.outgoing_edges().is_empty() {
        instruction_count_from_entry = instruction_count_from_entry.checked_sub(1)?;
    }
    (instruction_count_from_entry != 0).then_some(instruction_count_from_entry)
}

fn static_prepared_register_exit_contract(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    op_count: u16,
    instruction_width: u64,
) -> EffectGraphPreparedExitContract {
    if let Some(exit_contract) =
        static_prepared_terminal_branch_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width)
    {
        return exit_contract;
    }
    EffectGraphPreparedExitContract::static_fallthrough(static_prepared_entry_fallthrough_program_counter(instruction_address, execution_mode, op_count))
}

fn merge_static_prepared_block_memory_entry_imports_in_scratch(scratch: &mut ScratchVec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>) {
    scratch.as_mut_slice().sort_by_key(|entry_import| {
        (
            entry_import.instruction_address(),
            execution_mode_rank(entry_import.execution_mode()),
            prepared_memory_entry_kind_rank(entry_import.kind()),
            u16::MAX.saturating_sub(entry_import.op_count()),
            u64::MAX.saturating_sub(entry_import.memory_effect_layout().transfer_byte_count()),
        )
    });
    scratch.dedup_by(|left, right| {
        left.instruction_address() == right.instruction_address() && left.execution_mode() == right.execution_mode() && left.kind() == right.kind()
    });
}

fn static_prepared_block_memory_entry_import_from_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    if !block.has_memory_effect() {
        return None;
    }
    let has_known_generic_direct_memory_layout =
        block.memory_effect_pattern() == EffectGraphMemoryEffectPattern::GenericMemoryEffect && block.memory_effect_layout().is_known();
    if block.memory_effect_pattern() != EffectGraphMemoryEffectPattern::BlockMemoryCandidate
        && !block.is_straight_line_optimizable_candidate()
        && !has_known_generic_direct_memory_layout
    {
        return None;
    }
    let instruction_address = static_prepared_memory_effect_entry_address(block)?;
    let instruction_width = execution_mode.instruction_width_bytes() as u64;
    let instruction_count_from_entry = static_prepared_memory_effect_instruction_count_from_entry(block, instruction_address, instruction_width)?;
    if block.memory_effect_pattern() != EffectGraphMemoryEffectPattern::BlockMemoryCandidate
        && block.memory_effect_pattern() != EffectGraphMemoryEffectPattern::GenericMemoryEffect
        && instruction_count_from_entry != block.memory_effect_instruction_count()
    {
        return None;
    }
    let is_block_memory_candidate = block.memory_effect_pattern() == EffectGraphMemoryEffectPattern::BlockMemoryCandidate;
    if is_block_memory_candidate && block.memory_effect_layout().transfer_byte_count() < 16 {
        return None;
    }
    if is_block_memory_candidate && block.memory_effect_instruction_count() != 1 {
        return None;
    }
    if is_block_memory_candidate && execution_mode == ArmExecutionMode::Thumb {
        return None;
    }
    let direct_memory_instruction_count_from_entry = if block.memory_effect_pattern() == EffectGraphMemoryEffectPattern::GenericMemoryEffect {
        static_prepared_direct_memory_instruction_count_from_generic_block(block, instruction_address, instruction_width, instruction_count_from_entry)
    } else {
        None
    };
    let is_direct_memory_candidate = direct_memory_instruction_count_from_entry.is_some();
    let op_count = if is_block_memory_candidate {
        1
    } else if is_direct_memory_candidate {
        u16::try_from(direct_memory_instruction_count_from_entry?).ok()?
    } else {
        u16::try_from(instruction_count_from_entry).ok()?
    };
    if block.memory_effect_pattern() == EffectGraphMemoryEffectPattern::GenericMemoryEffect && !is_direct_memory_candidate {
        return None;
    }
    let exit_contract = static_prepared_memory_effect_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width);
    Some(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
        instruction_address,
        execution_mode,
        static_prepared_memory_effect_entry_kind(block),
        op_count,
        block.memory_effect_layout(),
        exit_contract,
    ))
}

fn collect_static_thumb_special_block_memory_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    range_scratch: &mut RuntimeGbaEffectGraphAnalysisRangeScratch,
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    collect_linear_instruction_ranges_into_scratch(rom_region, 2, &mut range_scratch.thumb_ranges);
    let mut outputs = collect_static_thumb_single_register_block_copy_entry_imports(rom_region, range_scratch.thumb_ranges.as_slice());
    outputs.append(&mut collect_static_thumb_block_transfer_entry_imports(
        rom_region,
        range_scratch.thumb_ranges.as_slice(),
    ));
    outputs
}

fn collect_static_thumb_seeded_special_block_memory_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    seed_addresses: &[u64],
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    let mut outputs = collect_static_thumb_seeded_single_register_block_copy_entry_imports(rom_region, seed_addresses);
    outputs.append(&mut collect_static_thumb_seeded_block_transfer_entry_imports(rom_region, seed_addresses));
    outputs
}

fn collect_static_thumb_single_register_block_copy_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    ranges: &[RuntimeGbaEffectGraphAnalysisRange],
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    let rom_bytes = rom_region.current_values();
    if gba_effect_graph_independent_range_partitioning().should_run_parallel(ranges.len()) {
        return ranges
            .par_iter()
            .map(|range| RuntimeGbaEffectGraphPreparedImportOutput {
                static_prepared_register_entry_imports: Vec::new(),
                static_prepared_block_memory_entry_imports: collect_static_thumb_single_register_block_copy_entry_imports_from_range(
                    rom_region.base_address(),
                    rom_bytes,
                    *range,
                ),
            })
            .collect();
    }

    vec![RuntimeGbaEffectGraphPreparedImportOutput {
        static_prepared_register_entry_imports: Vec::new(),
        static_prepared_block_memory_entry_imports: ranges
            .iter()
            .flat_map(|range| collect_static_thumb_single_register_block_copy_entry_imports_from_range(rom_region.base_address(), rom_bytes, *range))
            .collect(),
    }]
}

fn collect_static_thumb_single_register_block_copy_entry_imports_from_range(
    base_address: u64,
    rom_bytes: &[u8],
    range: RuntimeGbaEffectGraphAnalysisRange,
) -> Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    let mut imports = Vec::new();
    let mut byte_offset = range.start_byte_offset();
    while byte_offset.saturating_add(4) <= range.end_byte_offset() {
        if let Some(entry_import) = static_thumb_single_register_block_copy_entry_import(base_address, rom_bytes, byte_offset, range.end_byte_offset()) {
            imports.push(entry_import);
        }
        byte_offset += 2;
    }
    imports
}

fn collect_static_thumb_seeded_single_register_block_copy_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    seed_addresses: &[u64],
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    let rom_bytes = rom_region.current_values();
    let aligned_byte_count = rom_bytes.len() & !1;
    if gba_effect_graph_independent_range_partitioning().should_run_parallel(seed_addresses.len()) {
        return seed_addresses
            .par_iter()
            .filter_map(|seed_address| {
                let byte_offset = local_offset_for_seed(rom_region, aligned_byte_count, *seed_address, 2)?;
                static_thumb_single_register_block_copy_entry_import(rom_region.base_address(), rom_bytes, byte_offset, aligned_byte_count)
            })
            .map(|entry_import| RuntimeGbaEffectGraphPreparedImportOutput {
                static_prepared_register_entry_imports: Vec::new(),
                static_prepared_block_memory_entry_imports: vec![entry_import],
            })
            .collect();
    }

    let static_prepared_block_memory_entry_imports = seed_addresses
        .iter()
        .filter_map(|seed_address| {
            let byte_offset = local_offset_for_seed(rom_region, aligned_byte_count, *seed_address, 2)?;
            static_thumb_single_register_block_copy_entry_import(rom_region.base_address(), rom_bytes, byte_offset, aligned_byte_count)
        })
        .collect();
    vec![RuntimeGbaEffectGraphPreparedImportOutput {
        static_prepared_register_entry_imports: Vec::new(),
        static_prepared_block_memory_entry_imports,
    }]
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ThumbSingleRegisterBlockTransferShape {
    base_register_index: u8,
    data_register_index: u8,
}

fn static_thumb_single_register_block_copy_entry_import(
    base_address: u64,
    rom_bytes: &[u8],
    byte_offset: usize,
    end_byte_offset: usize,
) -> Option<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    let (source_base_register_index, destination_base_register_index, data_register_index) = static_thumb_block_copy_pair_shape(rom_bytes, byte_offset)?;
    if source_base_register_index == destination_base_register_index {
        return None;
    }

    let bounded_end_offset = end_byte_offset.min(rom_bytes.len() & !1);
    let mut pair_count = 1usize;
    while pair_count < GBA_EFFECT_GRAPH_THUMB_COPY_PAIR_MAX_PAIR_COUNT {
        let pair_byte_offset = byte_offset.saturating_add(pair_count.saturating_mul(4));
        if pair_byte_offset.saturating_add(4) > bounded_end_offset {
            break;
        }
        if static_thumb_block_copy_pair_shape(rom_bytes, pair_byte_offset)
            != Some((source_base_register_index, destination_base_register_index, data_register_index))
        {
            break;
        }
        pair_count = pair_count.saturating_add(1);
    }
    if pair_count < GBA_EFFECT_GRAPH_THUMB_COPY_PAIR_MIN_PAIR_COUNT {
        return None;
    }

    let instruction_address = u32::try_from(base_address.checked_add(byte_offset as u64)?).ok()?;
    let copy_pair_op_count = pair_count.checked_mul(2)?;
    let (op_count, exit_contract) = static_thumb_single_register_block_copy_loop_exit_contract(
        base_address,
        rom_bytes,
        byte_offset,
        bounded_end_offset,
        copy_pair_op_count,
        instruction_address,
        source_base_register_index,
        destination_base_register_index,
        data_register_index,
    )
    .unwrap_or((
        u16::try_from(copy_pair_op_count).ok()?,
        EffectGraphPreparedExitContract::static_fallthrough(static_prepared_entry_fallthrough_program_counter(
            instruction_address,
            ArmExecutionMode::Thumb,
            u16::try_from(copy_pair_op_count).ok()?,
        )),
    ));
    Some(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
        instruction_address,
        ArmExecutionMode::Thumb,
        EffectGraphPreparedMemoryEntryKind::BlockMemory,
        op_count,
        EffectGraphMemoryEffectLayout::copy(
            source_base_register_index,
            destination_base_register_index,
            data_register_index,
            4,
            pair_count as u32,
            0,
            0,
        ),
        exit_contract,
    ))
}

fn static_thumb_single_register_block_copy_loop_exit_contract(
    base_address: u64,
    rom_bytes: &[u8],
    byte_offset: usize,
    end_byte_offset: usize,
    copy_pair_op_count: usize,
    instruction_address: u32,
    source_base_register_index: u8,
    destination_base_register_index: u8,
    data_register_index: u8,
) -> Option<(u16, EffectGraphPreparedExitContract)> {
    let subtract_byte_offset = byte_offset.checked_add(copy_pair_op_count.checked_mul(2)?)?;
    let compare_byte_offset = subtract_byte_offset.checked_add(2)?;
    let branch_byte_offset = compare_byte_offset.checked_add(2)?;
    if branch_byte_offset.checked_add(2)? > end_byte_offset {
        return None;
    }
    let subtract_opcode = u16::from_le_bytes([
        rom_bytes[subtract_byte_offset],
        rom_bytes[subtract_byte_offset + 1],
    ]);
    let compare_opcode = u16::from_le_bytes([
        rom_bytes[compare_byte_offset],
        rom_bytes[compare_byte_offset + 1],
    ]);
    let loop_register_index = static_thumb_subtract_compare_immediate_loop_register(subtract_opcode, compare_opcode)?;
    if loop_register_index == source_base_register_index || loop_register_index == destination_base_register_index || loop_register_index == data_register_index
    {
        return None;
    }
    let branch_opcode = u16::from_le_bytes([rom_bytes[branch_byte_offset], rom_bytes[branch_byte_offset + 1]]);
    if branch_opcode & 0xFF00 != 0xD800 {
        return None;
    }
    let branch_instruction_address = base_address.checked_add(branch_byte_offset as u64)?;
    let branch_target_address = thumb_conditional_branch_target(branch_instruction_address, branch_opcode);
    if branch_target_address != u64::from(instruction_address) {
        return None;
    }
    let op_count = u16::try_from(copy_pair_op_count.checked_add(2)?).ok()?;
    let expected_branch_address = u64::from(instruction_address).checked_add(u64::from(op_count).checked_mul(2)?)?;
    if branch_instruction_address != expected_branch_address {
        return None;
    }
    Some((
        op_count,
        EffectGraphPreparedExitContract::conditional_branch(
            branch_instruction_address,
            u32::from(branch_opcode),
            branch_instruction_address.checked_add(4)?,
            branch_target_address.checked_add(4)?,
        ),
    ))
}

fn static_thumb_subtract_compare_immediate_loop_register(
    subtract_opcode: u16,
    compare_opcode: u16,
) -> Option<u8> {
    if subtract_opcode & 0xF800 != 0x3800 || compare_opcode & 0xF800 != 0x2800 {
        return None;
    }
    let subtract_register_index = ((subtract_opcode >> 8) & 0x7) as u8;
    let compare_register_index = ((compare_opcode >> 8) & 0x7) as u8;
    let subtract_immediate = subtract_opcode & 0x00FF;
    let compare_immediate = compare_opcode & 0x00FF;
    (subtract_register_index == compare_register_index && subtract_immediate > compare_immediate).then_some(subtract_register_index)
}

fn static_thumb_block_copy_pair_shape(
    rom_bytes: &[u8],
    byte_offset: usize,
) -> Option<(u8, u8, u8)> {
    if byte_offset.saturating_add(4) > rom_bytes.len() {
        return None;
    }
    let load_opcode = u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]);
    let store_opcode = u16::from_le_bytes([rom_bytes[byte_offset + 2], rom_bytes[byte_offset + 3]]);
    let load_shape = thumb_single_register_block_transfer_shape(load_opcode, THUMB_LOAD_MULTIPLE_OPCODE_BITS)?;
    let store_shape = thumb_single_register_block_transfer_shape(store_opcode, THUMB_STORE_MULTIPLE_OPCODE_BITS)?;
    if load_shape.data_register_index != store_shape.data_register_index {
        return None;
    }
    Some((load_shape.base_register_index, store_shape.base_register_index, load_shape.data_register_index))
}

fn thumb_single_register_block_transfer_shape(
    opcode: u16,
    expected_opcode_bits: u16,
) -> Option<ThumbSingleRegisterBlockTransferShape> {
    if opcode & THUMB_BLOCK_TRANSFER_OPCODE_MASK != expected_opcode_bits {
        return None;
    }
    let register_mask = opcode & 0x00FF;
    if register_mask.count_ones() != 1 {
        return None;
    }
    let base_register_index = ((opcode >> 8) & 0x7) as u8;
    let data_register_index = register_mask.trailing_zeros() as u8;
    if base_register_index == data_register_index {
        return None;
    }
    Some(ThumbSingleRegisterBlockTransferShape {
        base_register_index,
        data_register_index,
    })
}

fn collect_static_thumb_block_transfer_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    ranges: &[RuntimeGbaEffectGraphAnalysisRange],
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    let rom_bytes = rom_region.current_values();
    if gba_effect_graph_independent_range_partitioning().should_run_parallel(ranges.len()) {
        return ranges
            .par_iter()
            .map(|range| RuntimeGbaEffectGraphPreparedImportOutput {
                static_prepared_register_entry_imports: Vec::new(),
                static_prepared_block_memory_entry_imports: collect_static_thumb_block_transfer_entry_imports_from_range(
                    rom_region.base_address(),
                    rom_bytes,
                    *range,
                ),
            })
            .collect();
    }

    vec![RuntimeGbaEffectGraphPreparedImportOutput {
        static_prepared_register_entry_imports: Vec::new(),
        static_prepared_block_memory_entry_imports: ranges
            .iter()
            .flat_map(|range| collect_static_thumb_block_transfer_entry_imports_from_range(rom_region.base_address(), rom_bytes, *range))
            .collect(),
    }]
}

fn collect_static_thumb_block_transfer_entry_imports_from_range(
    base_address: u64,
    rom_bytes: &[u8],
    range: RuntimeGbaEffectGraphAnalysisRange,
) -> Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    let mut imports = Vec::new();
    let mut byte_offset = range.start_byte_offset();
    while byte_offset.saturating_add(2) <= range.end_byte_offset() {
        let opcode = u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]);
        let terminal_opcode = thumb_opcode_bits_at_local_offset(rom_bytes, byte_offset.saturating_add(2), range.end_byte_offset());
        if let Some(entry_import) = static_thumb_block_transfer_entry_import(base_address + byte_offset as u64, opcode, terminal_opcode) {
            imports.push(entry_import);
        }
        byte_offset += 2;
    }
    imports
}

fn collect_static_thumb_seeded_block_transfer_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    seed_addresses: &[u64],
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    let rom_bytes = rom_region.current_values();
    let aligned_byte_count = rom_bytes.len() & !1;
    if gba_effect_graph_independent_range_partitioning().should_run_parallel(seed_addresses.len()) {
        return seed_addresses
            .par_iter()
            .filter_map(|seed_address| {
                let byte_offset = local_offset_for_seed(rom_region, aligned_byte_count, *seed_address, 2)?;
                let opcode = u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]);
                let terminal_opcode = thumb_opcode_bits_at_local_offset(rom_bytes, byte_offset.saturating_add(2), aligned_byte_count);
                static_thumb_block_transfer_entry_import(*seed_address, opcode, terminal_opcode)
            })
            .map(|entry_import| RuntimeGbaEffectGraphPreparedImportOutput {
                static_prepared_register_entry_imports: Vec::new(),
                static_prepared_block_memory_entry_imports: vec![entry_import],
            })
            .collect();
    }

    let static_prepared_block_memory_entry_imports = seed_addresses
        .iter()
        .filter_map(|seed_address| {
            let byte_offset = local_offset_for_seed(rom_region, aligned_byte_count, *seed_address, 2)?;
            let opcode = u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]);
            let terminal_opcode = thumb_opcode_bits_at_local_offset(rom_bytes, byte_offset.saturating_add(2), aligned_byte_count);
            static_thumb_block_transfer_entry_import(*seed_address, opcode, terminal_opcode)
        })
        .collect();
    vec![RuntimeGbaEffectGraphPreparedImportOutput {
        static_prepared_register_entry_imports: Vec::new(),
        static_prepared_block_memory_entry_imports,
    }]
}

fn static_thumb_block_transfer_entry_import(
    address: u64,
    opcode: u16,
    terminal_opcode: Option<u16>,
) -> Option<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    if opcode & 0xF000 != 0xC000 && opcode & 0xF600 != 0xB400 {
        return None;
    }
    let instruction = classify_thumb_instruction(address, opcode);
    let shape = instruction.memory_operand_shape();
    let base_register_index = shape.base_register_index()?;
    if !shape.is_known()
        || !thumb_block_transfer_shape_can_import_as_prepared(
            instruction.memory_effect_kind(),
            base_register_index,
            shape.data_register_mask(),
            shape.block_transfer_increments_address(),
            shape.block_transfer_pre_indexes(),
        )
    {
        return None;
    }
    let instruction_address = u32::try_from(address).ok()?;
    let exit_contract = terminal_opcode
        .filter(|opcode_bits| thumb_branch_exchange_opcode_can_import_as_indirect_exit(*opcode_bits))
        .map(|opcode_bits| {
            EffectGraphPreparedExitContract::indirect_branch(
                u64::from(instruction_address) + u64::from(ArmExecutionMode::Thumb.instruction_width_bytes()),
                u32::from(opcode_bits),
            )
        })
        .unwrap_or_else(|| {
            EffectGraphPreparedExitContract::static_fallthrough(static_prepared_entry_fallthrough_program_counter(
                instruction_address,
                ArmExecutionMode::Thumb,
                1,
            ))
        });
    Some(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
        instruction_address,
        ArmExecutionMode::Thumb,
        EffectGraphPreparedMemoryEntryKind::BlockMemory,
        1,
        EffectGraphMemoryEffectLayout::block_memory_with_kind_and_addressing(
            instruction.memory_effect_kind(),
            base_register_index,
            shape.data_register_mask(),
            shape.ordered_data_register_slots(),
            shape.access_byte_width(),
            u32::from(shape.access_count()),
            shape.block_transfer_increments_address(),
            shape.block_transfer_pre_indexes(),
            shape.block_transfer_writes_back(),
        ),
        exit_contract,
    ))
}

fn thumb_opcode_bits_at_local_offset(
    rom_bytes: &[u8],
    byte_offset: usize,
    end_byte_offset: usize,
) -> Option<u16> {
    (byte_offset.saturating_add(2) <= end_byte_offset && byte_offset.saturating_add(2) <= rom_bytes.len())
        .then(|| u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]))
}

const fn thumb_branch_exchange_opcode_can_import_as_indirect_exit(opcode_bits: u16) -> bool {
    opcode_bits & THUMB_HIGH_REGISTER_CLASS_MASK == THUMB_HIGH_REGISTER_CLASS_BITS
        && opcode_bits & THUMB_HIGH_REGISTER_OPERATION_MASK == THUMB_HIGH_REGISTER_BRANCH_EXCHANGE_BITS
        && opcode_bits & THUMB_HIGH_REGISTER_DESTINATION_HIGH_BIT == 0
}

fn thumb_block_transfer_shape_can_import_as_prepared(
    effect_kind: EffectGraphMemoryEffectKind,
    base_register_index: u8,
    register_list: u16,
    increment_address: bool,
    pre_index: bool,
) -> bool {
    const LOW_REGISTER_MASK: u16 = 0x00FF;
    const PUSH_REGISTER_MASK: u16 = LOW_REGISTER_MASK | (1u16 << 14);
    const POP_REGISTER_MASK: u16 = LOW_REGISTER_MASK | (1u16 << 15);
    if register_list == 0 {
        return false;
    }
    match effect_kind {
        EffectGraphMemoryEffectKind::BlockRead => {
            if !increment_address || pre_index {
                return false;
            }
            if base_register_index == 13 {
                return register_list & !POP_REGISTER_MASK == 0;
            }
            base_register_index <= 7 && register_list & !LOW_REGISTER_MASK == 0
        }
        EffectGraphMemoryEffectKind::BlockWrite => {
            if base_register_index == 13 {
                return !increment_address && pre_index && register_list & !PUSH_REGISTER_MASK == 0;
            }
            base_register_index <= 7
                && increment_address
                && !pre_index
                && register_list & !LOW_REGISTER_MASK == 0
                && register_list & (1u16 << base_register_index) == 0
        }
        _ => false,
    }
}

const fn execution_mode_rank(execution_mode: ArmExecutionMode) -> u8 {
    match execution_mode {
        ArmExecutionMode::Arm => 0,
        ArmExecutionMode::Thumb => 1,
    }
}

const fn prepared_memory_entry_kind_rank(kind: EffectGraphPreparedMemoryEntryKind) -> u8 {
    match kind {
        EffectGraphPreparedMemoryEntryKind::DirectMemory => 0,
        EffectGraphPreparedMemoryEntryKind::DenseMemory => 1,
        EffectGraphPreparedMemoryEntryKind::BlockMemory => 2,
        EffectGraphPreparedMemoryEntryKind::None => 3,
    }
}

fn static_prepared_memory_effect_entry_address(block: &EffectGraphBlock) -> Option<u32> {
    let address = match block.memory_effect_pattern() {
        EffectGraphMemoryEffectPattern::BlockMemoryCandidate => block.first_block_memory_effect_address()?,
        EffectGraphMemoryEffectPattern::CopyCandidate | EffectGraphMemoryEffectPattern::FillCandidate | EffectGraphMemoryEffectPattern::TableInitCandidate => {
            block.first_memory_effect_address()?
        }
        EffectGraphMemoryEffectPattern::GenericMemoryEffect => block.start_address(),
        EffectGraphMemoryEffectPattern::None => return None,
    };
    u32::try_from(address).ok()
}

fn static_prepared_memory_effect_instruction_count_from_entry(
    block: &EffectGraphBlock,
    instruction_address: u32,
    instruction_width: u64,
) -> Option<usize> {
    let mut instruction_count_from_entry = usize::try_from(
        block
            .end_address_exclusive()
            .saturating_sub(u64::from(instruction_address))
            / instruction_width,
    )
    .ok()?;
    if block.memory_effect_pattern() == EffectGraphMemoryEffectPattern::GenericMemoryEffect && !block.outgoing_edges().is_empty() {
        instruction_count_from_entry = instruction_count_from_entry.checked_sub(1)?;
        let prepared_end_address = u64::from(instruction_address).saturating_add((instruction_count_from_entry as u64).saturating_mul(instruction_width));
        if block.first_memory_effect_address()? >= prepared_end_address {
            return None;
        }
    }
    (instruction_count_from_entry != 0).then_some(instruction_count_from_entry)
}

fn static_prepared_direct_memory_instruction_count_from_generic_block(
    block: &EffectGraphBlock,
    instruction_address: u32,
    instruction_width: u64,
    instruction_count_from_entry: usize,
) -> Option<usize> {
    let first_memory_effect_address = block.first_memory_effect_address()?;
    if first_memory_effect_address < u64::from(instruction_address) || instruction_width == 0 {
        return None;
    }
    let capped_instruction_count = instruction_count_from_entry.min(GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT);
    let imported_end_address = u64::from(instruction_address).saturating_add((capped_instruction_count as u64).saturating_mul(instruction_width));
    if first_memory_effect_address >= imported_end_address {
        return None;
    }
    (capped_instruction_count != 0).then_some(capped_instruction_count)
}

fn static_prepared_memory_effect_exit_contract(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    op_count: u16,
    instruction_width: u64,
) -> EffectGraphPreparedExitContract {
    if let Some(exit_contract) =
        static_prepared_terminal_branch_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width)
    {
        return exit_contract;
    }
    EffectGraphPreparedExitContract::static_fallthrough(static_prepared_entry_fallthrough_program_counter(instruction_address, execution_mode, op_count))
}

fn static_prepared_terminal_branch_exit_contract(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    op_count: u16,
    instruction_width: u64,
) -> Option<EffectGraphPreparedExitContract> {
    let pipeline_bias = u64::from(execution_mode.instruction_width_bytes()).checked_mul(2)?;
    let opcode_bits = match execution_mode {
        emulation_arm_core::ArmExecutionMode::Arm => {
            if instruction_width != 4 {
                return None;
            }
            arm_opcode_bits_at_address(
                rom_region,
                u64::from(instruction_address).checked_add(u64::from(op_count).checked_mul(instruction_width)?)?,
            )?
        }
        emulation_arm_core::ArmExecutionMode::Thumb => {
            if instruction_width != 2 {
                return None;
            }
            u32::from(thumb_opcode_bits_at_address(
                rom_region,
                u64::from(instruction_address).checked_add(u64::from(op_count).checked_mul(instruction_width)?)?,
            )?)
        }
    };
    if execution_mode == emulation_arm_core::ArmExecutionMode::Arm && !static_prepared_terminal_arm_branch_opcode_is_supported(opcode_bits) {
        return None;
    }
    let terminal_instruction_address = u64::from(instruction_address).checked_add(u64::from(op_count).checked_mul(instruction_width)?)?;
    let expected_fallthrough_address = terminal_instruction_address.checked_add(instruction_width)?;
    if block.end_address_exclusive() != expected_fallthrough_address {
        return None;
    }
    if execution_mode == emulation_arm_core::ArmExecutionMode::Thumb
        && thumb_branch_exchange_opcode_can_import_as_indirect_exit(opcode_bits as u16)
        && block
            .outgoing_edges()
            .iter()
            .any(|edge| matches!(edge.kind(), EffectGraphEdgeKind::IndirectBranch))
    {
        return Some(EffectGraphPreparedExitContract::indirect_branch(terminal_instruction_address, opcode_bits));
    }
    if let Some(taken_address) = block
        .outgoing_edges()
        .iter()
        .find(|edge| matches!(edge.kind(), EffectGraphEdgeKind::ConditionalBranch))
        .and_then(|edge| edge.target_address())
    {
        let fallthrough_address = block
            .outgoing_edges()
            .iter()
            .find(|edge| matches!(edge.kind(), EffectGraphEdgeKind::Fallthrough))
            .and_then(|edge| edge.target_address())?;
        if fallthrough_address != expected_fallthrough_address {
            return None;
        }
        return Some(EffectGraphPreparedExitContract::conditional_branch(
            terminal_instruction_address,
            opcode_bits,
            fallthrough_address.checked_add(pipeline_bias)?,
            taken_address.checked_add(pipeline_bias)?,
        ));
    }
    let taken_address = block
        .outgoing_edges()
        .iter()
        .find(|edge| matches!(edge.kind(), EffectGraphEdgeKind::Branch))
        .and_then(|edge| edge.target_address())?;
    Some(EffectGraphPreparedExitContract::unconditional_branch(
        terminal_instruction_address,
        opcode_bits,
        taken_address.checked_add(pipeline_bias)?,
    ))
}

fn static_prepared_entry_fallthrough_program_counter(
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    op_count: u16,
) -> u64 {
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    u64::from(instruction_address).wrapping_add(
        u64::from(op_count)
            .saturating_add(2)
            .saturating_mul(instruction_width),
    )
}

fn thumb_opcode_bits_at_address(
    rom_region: EffectGraphExecutableRegion<'_>,
    instruction_address: u64,
) -> Option<u16> {
    let rom_bytes = rom_region.current_values();
    let aligned_byte_count = rom_bytes.len() & !1;
    let byte_offset = local_offset_for_seed(rom_region, aligned_byte_count, instruction_address, 2)?;
    Some(u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]))
}

fn arm_opcode_bits_at_address(
    rom_region: EffectGraphExecutableRegion<'_>,
    instruction_address: u64,
) -> Option<u32> {
    let rom_bytes = rom_region.current_values();
    let aligned_byte_count = rom_bytes.len() & !3;
    let byte_offset = local_offset_for_seed(rom_region, aligned_byte_count, instruction_address, 4)?;
    Some(u32::from_le_bytes([
        rom_bytes[byte_offset],
        rom_bytes[byte_offset + 1],
        rom_bytes[byte_offset + 2],
        rom_bytes[byte_offset + 3],
    ]))
}

const fn static_prepared_terminal_arm_branch_opcode_is_supported(opcode_bits: u32) -> bool {
    opcode_bits & 0x0E00_0000 == 0x0A00_0000 && opcode_bits & (1 << 24) == 0
}

const fn static_prepared_memory_effect_entry_kind(block: &EffectGraphBlock) -> EffectGraphPreparedMemoryEntryKind {
    match block.memory_effect_pattern() {
        EffectGraphMemoryEffectPattern::BlockMemoryCandidate => EffectGraphPreparedMemoryEntryKind::BlockMemory,
        EffectGraphMemoryEffectPattern::CopyCandidate | EffectGraphMemoryEffectPattern::FillCandidate | EffectGraphMemoryEffectPattern::TableInitCandidate => {
            EffectGraphPreparedMemoryEntryKind::DenseMemory
        }
        EffectGraphMemoryEffectPattern::GenericMemoryEffect => EffectGraphPreparedMemoryEntryKind::DirectMemory,
        EffectGraphMemoryEffectPattern::None => EffectGraphPreparedMemoryEntryKind::None,
    }
}

fn bundle_stats(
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

fn saturating_nanoseconds(duration: Duration) -> u64 {
    duration.as_nanos().min(u128::from(u64::MAX)) as u64
}

fn linear_build_range_stats(rom_region: EffectGraphExecutableRegion<'_>) -> RuntimeGbaEffectGraphBuildRangeStats {
    RuntimeGbaEffectGraphBuildRangeStats::new(
        linear_instruction_range_count(rom_region, 4),
        linear_instruction_range_count(rom_region, 2),
        0,
        0,
        GBA_EFFECT_GRAPH_ANALYSIS_RANGE_TARGET_BYTES,
    )
}

fn seeded_build_range_stats(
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

fn linear_instruction_range_count(
    rom_region: EffectGraphExecutableRegion<'_>,
    instruction_byte_len: usize,
) -> usize {
    let aligned_byte_count = rom_region.current_values().len() & !(instruction_byte_len - 1);
    let target_byte_count = aligned_target_byte_count(instruction_byte_len);
    aligned_byte_count.saturating_add(target_byte_count - 1) / target_byte_count
}

fn seeded_instruction_range_count(
    rom_region: EffectGraphExecutableRegion<'_>,
    seed_addresses: &[u64],
    instruction_byte_len: usize,
) -> usize {
    let aligned_byte_count = rom_region.current_values().len() & !(instruction_byte_len - 1);
    seed_addresses
        .iter()
        .filter(|seed_address| local_offset_for_seed(rom_region, aligned_byte_count, **seed_address, instruction_byte_len).is_some())
        .count()
}

fn aligned_target_byte_count(instruction_byte_len: usize) -> usize {
    let target_byte_count = GBA_EFFECT_GRAPH_ANALYSIS_RANGE_TARGET_BYTES.max(instruction_byte_len) & !(instruction_byte_len - 1);
    target_byte_count.max(instruction_byte_len)
}

fn collect_linear_instruction_ranges_into_scratch(
    rom_region: EffectGraphExecutableRegion<'_>,
    instruction_byte_len: usize,
    ranges: &mut ScratchVec<RuntimeGbaEffectGraphAnalysisRange>,
) {
    let aligned_byte_count = rom_region.current_values().len() & !(instruction_byte_len - 1);
    let target_byte_count = aligned_target_byte_count(instruction_byte_len);
    ranges.reset_with_min_capacity(linear_instruction_range_count(rom_region, instruction_byte_len));
    let mut start_byte_offset = 0usize;
    while start_byte_offset < aligned_byte_count {
        let end_byte_offset = start_byte_offset
            .saturating_add(target_byte_count)
            .min(aligned_byte_count);
        ranges.push(RuntimeGbaEffectGraphAnalysisRange::new(start_byte_offset, end_byte_offset));
        start_byte_offset = end_byte_offset;
    }
}

fn collect_seeded_instruction_ranges_into_scratch(
    rom_region: EffectGraphExecutableRegion<'_>,
    seed_addresses: &[u64],
    instruction_byte_len: usize,
    ranges: &mut ScratchVec<RuntimeGbaEffectGraphAnalysisRange>,
) {
    let aligned_byte_count = rom_region.current_values().len() & !(instruction_byte_len - 1);
    let max_seed_window_bytes = GBA_EFFECT_GRAPH_REFINEMENT_MAX_INSTRUCTIONS_PER_SEED.saturating_mul(instruction_byte_len);
    ranges.reset_with_min_capacity(seeded_instruction_range_count(rom_region, seed_addresses, instruction_byte_len));
    for seed_address in seed_addresses {
        let Some(start_byte_offset) = local_offset_for_seed(rom_region, aligned_byte_count, *seed_address, instruction_byte_len) else {
            continue;
        };
        let end_byte_offset = start_byte_offset
            .saturating_add(max_seed_window_bytes)
            .min(aligned_byte_count);
        ranges.push(RuntimeGbaEffectGraphAnalysisRange::new(start_byte_offset, end_byte_offset));
    }
}

fn collect_parallel_instruction_fact_sets_into_scratch(
    rom_region: EffectGraphExecutableRegion<'_>,
    range_scratch: &RuntimeGbaEffectGraphAnalysisRangeScratch,
    seeded: bool,
    fact_scratch: &mut RuntimeGbaEffectGraphInstructionFactScratch,
) {
    let work_ranges = range_scratch.instruction_fact_work_ranges();
    let rom_bytes = rom_region.current_values();
    if gba_effect_graph_independent_range_partitioning().should_run_parallel(work_ranges.len()) {
        let output_shards = collect_parallel_instruction_fact_output_shards(rom_region.base_address(), rom_bytes, work_ranges, seeded);
        fact_scratch.append_output_shards(output_shards);
    } else {
        fact_scratch.reset_for_work_ranges(work_ranges, seeded);
        for work_range in work_ranges {
            collect_instruction_facts_from_work_range_into_scratch(rom_region.base_address(), rom_bytes, *work_range, seeded, fact_scratch);
        }
    }
}

fn collect_parallel_instruction_fact_output_shards(
    base_address: u64,
    rom_bytes: &[u8],
    work_ranges: &[RuntimeGbaEffectGraphInstructionFactWorkRange],
    seeded: bool,
) -> RuntimeGbaEffectGraphInstructionFactOutputShards {
    let shards: Vec<RuntimeGbaEffectGraphInstructionFactOutput> = work_ranges
        .par_iter()
        .map(|work_range| collect_instruction_fact_output_from_work_range(base_address, rom_bytes, *work_range, seeded))
        .collect();

    RuntimeGbaEffectGraphInstructionFactOutputShards::from_shards(shards)
}

fn collect_instruction_fact_output_from_work_range(
    base_address: u64,
    rom_bytes: &[u8],
    work_range: RuntimeGbaEffectGraphInstructionFactWorkRange,
    seeded: bool,
) -> RuntimeGbaEffectGraphInstructionFactOutput {
    let facts = match (work_range.instruction_set, seeded) {
        (EffectInstructionSet::ARM7TDMI_ARM, true) => collect_seeded_instruction_facts_from_range(
            base_address,
            rom_bytes,
            work_range.range,
            work_range.instruction_byte_len,
            classify_arm_instruction_from_bytes,
        ),
        (EffectInstructionSet::ARM7TDMI_ARM, false) => collect_instruction_facts_from_range(
            base_address,
            rom_bytes,
            work_range.range,
            work_range.instruction_byte_len,
            classify_arm_instruction_from_bytes,
        ),
        (EffectInstructionSet::ARM7TDMI_THUMB, true) => collect_seeded_instruction_facts_from_range(
            base_address,
            rom_bytes,
            work_range.range,
            work_range.instruction_byte_len,
            classify_thumb_instruction_from_bytes,
        ),
        (EffectInstructionSet::ARM7TDMI_THUMB, false) => collect_instruction_facts_from_range(
            base_address,
            rom_bytes,
            work_range.range,
            work_range.instruction_byte_len,
            classify_thumb_instruction_from_bytes,
        ),
        _ => unreachable!("GBA effect graph startup only schedules ARM and Thumb ranges"),
    };
    RuntimeGbaEffectGraphInstructionFactOutput::new(work_range.instruction_set, facts)
}

fn collect_instruction_facts_from_work_range_into_scratch(
    base_address: u64,
    rom_bytes: &[u8],
    work_range: RuntimeGbaEffectGraphInstructionFactWorkRange,
    seeded: bool,
    scratch: &mut RuntimeGbaEffectGraphInstructionFactScratch,
) {
    match (work_range.instruction_set, seeded) {
        (EffectInstructionSet::ARM7TDMI_ARM, true) => collect_seeded_instruction_facts_from_range_into_scratch(
            base_address,
            rom_bytes,
            work_range.range,
            work_range.instruction_byte_len,
            classify_arm_instruction_from_bytes,
            &mut scratch.arm_facts,
        ),
        (EffectInstructionSet::ARM7TDMI_ARM, false) => collect_instruction_facts_from_range_into_scratch(
            base_address,
            rom_bytes,
            work_range.range,
            work_range.instruction_byte_len,
            classify_arm_instruction_from_bytes,
            &mut scratch.arm_facts,
        ),
        (EffectInstructionSet::ARM7TDMI_THUMB, true) => collect_seeded_instruction_facts_from_range_into_scratch(
            base_address,
            rom_bytes,
            work_range.range,
            work_range.instruction_byte_len,
            classify_thumb_instruction_from_bytes,
            &mut scratch.thumb_facts,
        ),
        (EffectInstructionSet::ARM7TDMI_THUMB, false) => collect_instruction_facts_from_range_into_scratch(
            base_address,
            rom_bytes,
            work_range.range,
            work_range.instruction_byte_len,
            classify_thumb_instruction_from_bytes,
            &mut scratch.thumb_facts,
        ),
        _ => {}
    }
}

fn collect_instruction_facts_from_range(
    base_address: u64,
    rom_bytes: &[u8],
    range: RuntimeGbaEffectGraphAnalysisRange,
    instruction_byte_len: usize,
    classify_instruction: impl Fn(u64, &[u8]) -> EffectGraphInstructionFacts + Copy,
) -> Vec<EffectGraphInstructionFacts> {
    let range_byte_count = range
        .end_byte_offset()
        .saturating_sub(range.start_byte_offset());
    let mut facts = Vec::with_capacity(range_byte_count / instruction_byte_len);
    let mut byte_offset = range.start_byte_offset();
    while byte_offset.saturating_add(instruction_byte_len) <= range.end_byte_offset() {
        let address = base_address + byte_offset as u64;
        facts.push(classify_instruction(address, &rom_bytes[byte_offset..byte_offset + instruction_byte_len]));
        byte_offset = byte_offset.saturating_add(instruction_byte_len);
    }
    facts
}

fn collect_instruction_facts_from_range_into_scratch(
    base_address: u64,
    rom_bytes: &[u8],
    range: RuntimeGbaEffectGraphAnalysisRange,
    instruction_byte_len: usize,
    classify_instruction: impl Fn(u64, &[u8]) -> EffectGraphInstructionFacts + Copy,
    facts: &mut ScratchVec<EffectGraphInstructionFacts>,
) {
    let mut byte_offset = range.start_byte_offset();
    while byte_offset.saturating_add(instruction_byte_len) <= range.end_byte_offset() {
        let address = base_address + byte_offset as u64;
        facts.push(classify_instruction(address, &rom_bytes[byte_offset..byte_offset + instruction_byte_len]));
        byte_offset = byte_offset.saturating_add(instruction_byte_len);
    }
}

fn collect_seeded_instruction_facts_from_range(
    base_address: u64,
    rom_bytes: &[u8],
    range: RuntimeGbaEffectGraphAnalysisRange,
    instruction_byte_len: usize,
    classify_instruction: impl Fn(u64, &[u8]) -> EffectGraphInstructionFacts + Copy,
) -> Vec<EffectGraphInstructionFacts> {
    let mut facts = Vec::with_capacity(GBA_EFFECT_GRAPH_REFINEMENT_MAX_INSTRUCTIONS_PER_SEED);
    let mut byte_offset = range.start_byte_offset();
    while byte_offset.saturating_add(instruction_byte_len) <= range.end_byte_offset() {
        let address = base_address + byte_offset as u64;
        let instruction = classify_instruction(address, &rom_bytes[byte_offset..byte_offset + instruction_byte_len]);
        let should_continue = instruction.fallthrough_address() == Some(instruction.end_address()) && !instruction.has_terminal_edge();
        byte_offset = byte_offset.saturating_add(instruction_byte_len);
        facts.push(instruction);

        if !should_continue {
            break;
        }
    }

    facts
}

fn collect_seeded_instruction_facts_from_range_into_scratch(
    base_address: u64,
    rom_bytes: &[u8],
    range: RuntimeGbaEffectGraphAnalysisRange,
    instruction_byte_len: usize,
    classify_instruction: impl Fn(u64, &[u8]) -> EffectGraphInstructionFacts + Copy,
    facts: &mut ScratchVec<EffectGraphInstructionFacts>,
) {
    let mut byte_offset = range.start_byte_offset();
    while byte_offset.saturating_add(instruction_byte_len) <= range.end_byte_offset() {
        let address = base_address + byte_offset as u64;
        let instruction = classify_instruction(address, &rom_bytes[byte_offset..byte_offset + instruction_byte_len]);
        let should_continue = instruction.fallthrough_address() == Some(instruction.end_address()) && !instruction.has_terminal_edge();
        byte_offset = byte_offset.saturating_add(instruction_byte_len);
        facts.push(instruction);

        if !should_continue {
            break;
        }
    }
}

fn estimated_instruction_fact_count(
    work_ranges: &[RuntimeGbaEffectGraphInstructionFactWorkRange],
    instruction_set: EffectInstructionSet,
    seeded: bool,
) -> usize {
    work_ranges
        .iter()
        .filter(|work_range| work_range.instruction_set == instruction_set)
        .map(|work_range| {
            if seeded {
                GBA_EFFECT_GRAPH_REFINEMENT_MAX_INSTRUCTIONS_PER_SEED
            } else {
                work_range
                    .range
                    .end_byte_offset()
                    .saturating_sub(work_range.range.start_byte_offset())
                    / work_range.instruction_byte_len
            }
        })
        .sum()
}

fn local_offset_for_seed(
    rom_region: EffectGraphExecutableRegion<'_>,
    aligned_byte_count: usize,
    seed_address: u64,
    instruction_byte_len: usize,
) -> Option<usize> {
    if seed_address < rom_region.base_address() {
        return None;
    }

    let byte_offset = seed_address.saturating_sub(rom_region.base_address());
    if byte_offset >= aligned_byte_count as u64 || byte_offset % instruction_byte_len as u64 != 0 {
        return None;
    }

    usize::try_from(byte_offset).ok()
}

fn classify_arm_instruction_from_bytes(
    address: u64,
    bytes: &[u8],
) -> EffectGraphInstructionFacts {
    classify_arm_instruction(address, u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn classify_arm_instruction(
    address: u64,
    opcode: u32,
) -> EffectGraphInstructionFacts {
    let fallthrough = Some(address + 4);
    if opcode & 0x0FFF_FFF0 == 0x012F_FF10 {
        let register_number = opcode & 0xF;
        let (class, edge) = if register_number == 14 {
            (EffectGraphInstructionClass::Return, EffectGraphEdge::return_edge())
        } else {
            (EffectGraphInstructionClass::Branch, EffectGraphEdge::indirect_branch())
        };
        return arm_instruction(address, class, None, EffectGraphInstructionEdges::one(edge));
    }

    if opcode & 0x0F00_0000 == 0x0F00_0000 {
        return arm_instruction(
            address,
            EffectGraphInstructionClass::System,
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::trap()),
        );
    }

    if opcode & 0x0E00_0000 == 0x0A00_0000 {
        let target_address = arm_branch_target(address, opcode);
        let is_link = opcode & (1 << 24) != 0;
        let is_unconditional = opcode >> 28 == 0xE;
        if is_link {
            return arm_instruction(
                address,
                EffectGraphInstructionClass::Call,
                fallthrough,
                EffectGraphInstructionEdges::two(EffectGraphEdge::call(Some(target_address)), EffectGraphEdge::fallthrough(address + 4)),
            );
        }
        if is_unconditional {
            return arm_instruction(
                address,
                EffectGraphInstructionClass::Branch,
                None,
                EffectGraphInstructionEdges::one(EffectGraphEdge::branch(target_address)),
            );
        }
        return arm_instruction(
            address,
            EffectGraphInstructionClass::Branch,
            fallthrough,
            EffectGraphInstructionEdges::two(EffectGraphEdge::conditional_branch(target_address), EffectGraphEdge::fallthrough(address + 4)),
        );
    }

    if opcode & 0x0E00_0000 == 0x0800_0000 {
        let loads_program_counter = opcode & (1 << 20) != 0 && opcode & (1 << 15) != 0;
        let memory_effect_kind = if opcode & (1 << 20) != 0 {
            EffectGraphMemoryEffectKind::BlockRead
        } else {
            EffectGraphMemoryEffectKind::BlockWrite
        };
        return arm_instruction_with_memory_effect_operand(
            address,
            if loads_program_counter {
                EffectGraphInstructionClass::Branch
            } else {
                EffectGraphInstructionClass::BlockMemory
            },
            memory_effect_kind,
            arm_block_memory_operand_shape(opcode),
            (!loads_program_counter).then_some(address + 4),
            if loads_program_counter {
                EffectGraphInstructionEdges::one(EffectGraphEdge::indirect_branch())
            } else {
                EffectGraphInstructionEdges::empty()
            },
        );
    }

    if opcode & 0x0C00_0000 == 0x0400_0000 {
        let loads_program_counter = opcode & (1 << 20) != 0 && ((opcode >> 12) & 0xF) == 15;
        let class = if loads_program_counter {
            EffectGraphInstructionClass::Branch
        } else if opcode & (1 << 20) != 0 {
            EffectGraphInstructionClass::MemoryRead
        } else {
            EffectGraphInstructionClass::MemoryWrite
        };
        return arm_instruction_with_memory_effect_operand(
            address,
            class,
            EffectGraphMemoryEffectKind::from_instruction_class(class),
            arm_single_transfer_operand_shape(opcode),
            (!loads_program_counter).then_some(address + 4),
            if loads_program_counter {
                EffectGraphInstructionEdges::one(EffectGraphEdge::indirect_branch())
            } else {
                EffectGraphInstructionEdges::empty()
            },
        );
    }

    if arm_halfword_signed_transfer_opcode_is_memory_effect(opcode) {
        let loads_program_counter = opcode & (1 << 20) != 0 && ((opcode >> 12) & 0xF) == 15;
        let class = if loads_program_counter {
            EffectGraphInstructionClass::Branch
        } else if opcode & (1 << 20) != 0 {
            EffectGraphInstructionClass::MemoryRead
        } else {
            EffectGraphInstructionClass::MemoryWrite
        };
        return arm_instruction_with_memory_effect_operand(
            address,
            class,
            EffectGraphMemoryEffectKind::from_instruction_class(class),
            arm_halfword_signed_transfer_operand_shape(opcode),
            (!loads_program_counter).then_some(address + 4),
            if loads_program_counter {
                EffectGraphInstructionEdges::one(EffectGraphEdge::indirect_branch())
            } else {
                EffectGraphInstructionEdges::empty()
            },
        );
    }

    if arm_data_processing_writes_program_counter(opcode) {
        return arm_instruction(
            address,
            EffectGraphInstructionClass::Branch,
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::indirect_branch()),
        );
    }

    arm_instruction(
        address,
        EffectGraphInstructionClass::RegisterOnly,
        fallthrough,
        EffectGraphInstructionEdges::empty(),
    )
}

fn classify_thumb_instruction(
    address: u64,
    opcode: u16,
) -> EffectGraphInstructionFacts {
    let fallthrough = Some(address + 2);
    if opcode & 0xFF00 == 0xDF00 || opcode & 0xFF00 == 0xDE00 || opcode & 0xF800 == 0xE800 {
        return thumb_instruction(
            address,
            EffectGraphInstructionClass::System,
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::trap()),
        );
    }

    if opcode & 0xF000 == 0xD000 && opcode & 0x0F00 != 0x0F00 {
        let target_address = thumb_conditional_branch_target(address, opcode);
        return thumb_instruction(
            address,
            EffectGraphInstructionClass::Branch,
            fallthrough,
            EffectGraphInstructionEdges::two(EffectGraphEdge::conditional_branch(target_address), EffectGraphEdge::fallthrough(address + 2)),
        );
    }

    if opcode & 0xF800 == 0xE000 {
        return thumb_instruction(
            address,
            EffectGraphInstructionClass::Branch,
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::branch(thumb_unconditional_branch_target(address, opcode))),
        );
    }

    if opcode & 0xF800 == 0xF000 || opcode & 0xF800 == 0xF800 {
        return thumb_instruction(
            address,
            EffectGraphInstructionClass::Call,
            fallthrough,
            EffectGraphInstructionEdges::one(EffectGraphEdge::call(None)),
        );
    }

    if opcode & 0xFF87 == 0x4700 {
        let register_number = (opcode >> 3) & 0xF;
        let (class, edge) = if register_number == 14 {
            (EffectGraphInstructionClass::Return, EffectGraphEdge::return_edge())
        } else {
            (EffectGraphInstructionClass::Branch, EffectGraphEdge::indirect_branch())
        };
        return thumb_instruction(address, class, None, EffectGraphInstructionEdges::one(edge));
    }

    if opcode & 0xFF00 == 0xBD00 {
        return thumb_instruction_with_memory_effect_operand(
            address,
            EffectGraphInstructionClass::BlockMemory,
            EffectGraphMemoryEffectKind::BlockRead,
            thumb_block_memory_operand_shape(opcode),
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge()),
        );
    }

    if opcode & 0xF000 == 0xC000 || opcode & 0xF600 == 0xB400 {
        return thumb_instruction_with_memory_effect_operand(
            address,
            EffectGraphInstructionClass::BlockMemory,
            thumb_block_memory_effect_kind(opcode),
            thumb_block_memory_operand_shape(opcode),
            fallthrough,
            EffectGraphInstructionEdges::empty(),
        );
    }

    if opcode & 0xF800 == 0x4800
        || opcode & 0xF200 == 0x5000
        || opcode & 0xF200 == 0x5200
        || opcode & 0xE000 == 0x6000
        || opcode & 0xF000 == 0x8000
        || opcode & 0xF000 == 0x9000
    {
        let class = if thumb_load_store_is_load(opcode) {
            EffectGraphInstructionClass::MemoryRead
        } else {
            EffectGraphInstructionClass::MemoryWrite
        };
        return thumb_instruction_with_memory_effect_operand(
            address,
            class,
            EffectGraphMemoryEffectKind::from_instruction_class(class),
            thumb_load_store_operand_shape(opcode),
            fallthrough,
            EffectGraphInstructionEdges::empty(),
        );
    }

    thumb_instruction(
        address,
        EffectGraphInstructionClass::RegisterOnly,
        fallthrough,
        EffectGraphInstructionEdges::empty(),
    )
}

fn classify_thumb_instruction_from_bytes(
    address: u64,
    bytes: &[u8],
) -> EffectGraphInstructionFacts {
    classify_thumb_instruction(address, u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn arm_instruction(
    address: u64,
    class: EffectGraphInstructionClass,
    fallthrough: Option<u64>,
    edges: EffectGraphInstructionEdges,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_edges(address, 4, EffectInstructionSet::ARM7TDMI_ARM, class, fallthrough, edges)
}

fn arm_instruction_with_memory_effect_operand(
    address: u64,
    class: EffectGraphInstructionClass,
    memory_effect_kind: EffectGraphMemoryEffectKind,
    memory_operand_shape: EffectGraphMemoryOperandShape,
    fallthrough: Option<u64>,
    edges: EffectGraphInstructionEdges,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
        address,
        4,
        EffectInstructionSet::ARM7TDMI_ARM,
        class,
        memory_effect_kind,
        memory_operand_shape,
        fallthrough,
        edges,
    )
}

fn thumb_instruction(
    address: u64,
    class: EffectGraphInstructionClass,
    fallthrough: Option<u64>,
    edges: EffectGraphInstructionEdges,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_edges(address, 2, EffectInstructionSet::ARM7TDMI_THUMB, class, fallthrough, edges)
}

fn thumb_instruction_with_memory_effect_operand(
    address: u64,
    class: EffectGraphInstructionClass,
    memory_effect_kind: EffectGraphMemoryEffectKind,
    memory_operand_shape: EffectGraphMemoryOperandShape,
    fallthrough: Option<u64>,
    edges: EffectGraphInstructionEdges,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
        address,
        2,
        EffectInstructionSet::ARM7TDMI_THUMB,
        class,
        memory_effect_kind,
        memory_operand_shape,
        fallthrough,
        edges,
    )
}

fn arm_branch_target(
    address: u64,
    opcode: u32,
) -> u64 {
    let signed_offset = ((opcode & 0x00FF_FFFF) as i32) << 8 >> 6;
    address
        .wrapping_add(8)
        .wrapping_add(signed_offset as i64 as u64)
}

fn thumb_conditional_branch_target(
    address: u64,
    opcode: u16,
) -> u64 {
    let signed_offset = ((opcode & 0x00FF) as i8 as i16 as i64) << 1;
    address.wrapping_add(4).wrapping_add(signed_offset as u64)
}

fn thumb_unconditional_branch_target(
    address: u64,
    opcode: u16,
) -> u64 {
    let signed_offset = ((opcode & 0x07FF) as i16) << 5 >> 4;
    address
        .wrapping_add(4)
        .wrapping_add(signed_offset as i64 as u64)
}

fn arm_data_processing_writes_program_counter(opcode: u32) -> bool {
    let is_data_processing = opcode & 0x0C00_0000 == 0;
    is_data_processing && ((opcode >> 12) & 0xF) == 15
}

fn thumb_load_store_is_load(opcode: u16) -> bool {
    if opcode & 0xF800 == 0x4800 {
        return true;
    }
    if opcode & 0xF000 == 0x9000 {
        return opcode & 0x0800 != 0;
    }
    opcode & 0x0800 != 0
}

fn arm_single_transfer_operand_shape(opcode: u32) -> EffectGraphMemoryOperandShape {
    let base_register_index = ((opcode >> 16) & 0xF) as u8;
    let data_register_index = ((opcode >> 12) & 0xF) as u8;
    let access_byte_width = if opcode & (1 << 22) != 0 { 1 } else { 4 };
    if opcode & (1 << 25) == 0 {
        EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, opcode & 0x0FFF)
    } else {
        EffectGraphMemoryOperandShape::register_offset(base_register_index, data_register_index, (opcode & 0xF) as u8, access_byte_width)
    }
}

fn arm_halfword_signed_transfer_opcode_is_memory_effect(opcode: u32) -> bool {
    if opcode & 0x0E00_0090 != 0x0000_0090 {
        return false;
    }
    let transfer_opcode_bits = (opcode >> 5) & 0x3;
    let load = opcode & (1 << 20) != 0;
    matches!((load, transfer_opcode_bits), (false, 0b01) | (true, 0b01 | 0b10 | 0b11))
}

fn arm_halfword_signed_transfer_operand_shape(opcode: u32) -> EffectGraphMemoryOperandShape {
    let base_register_index = ((opcode >> 16) & 0xF) as u8;
    let data_register_index = ((opcode >> 12) & 0xF) as u8;
    let transfer_opcode_bits = (opcode >> 5) & 0x3;
    let access_byte_width = if transfer_opcode_bits == 0b10 { 1 } else { 2 };
    if opcode & (1 << 22) != 0 {
        let immediate_offset = ((opcode & 0x0000_0F00) >> 4) | (opcode & 0x0000_000F);
        EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset)
    } else {
        EffectGraphMemoryOperandShape::register_offset(base_register_index, data_register_index, (opcode & 0xF) as u8, access_byte_width)
    }
}

fn arm_block_memory_operand_shape(opcode: u32) -> EffectGraphMemoryOperandShape {
    let register_list = (opcode & 0xFFFF) as u16;
    let load = opcode & (1 << 20) != 0;
    let base_register_index = ((opcode >> 16) & 0xF) as u8;
    let increment_address = opcode & (1 << 23) != 0;
    let pre_index = opcode & (1 << 24) != 0;
    let mut writeback = opcode & (1 << 21) != 0;
    if load && register_list & (1u16 << base_register_index) != 0 {
        writeback = false;
    }
    EffectGraphMemoryOperandShape::sequential_register_block_with_addressing(base_register_index, 4, register_list, increment_address, pre_index, writeback)
}

fn thumb_block_memory_effect_kind(opcode: u16) -> EffectGraphMemoryEffectKind {
    if opcode & 0x0800 != 0 {
        EffectGraphMemoryEffectKind::BlockRead
    } else {
        EffectGraphMemoryEffectKind::BlockWrite
    }
}

fn thumb_block_memory_operand_shape(opcode: u16) -> EffectGraphMemoryOperandShape {
    let load = opcode & 0x0800 != 0;
    let is_multiple_transfer = opcode & 0xF000 == 0xC000;
    let base_register_index = if is_multiple_transfer { ((opcode >> 8) & 0x7) as u8 } else { 13 };
    let register_list = thumb_block_memory_register_list(opcode);
    let increment_address = is_multiple_transfer || load;
    let pre_index = !is_multiple_transfer && !load;
    let mut writeback = true;
    if is_multiple_transfer && load && register_list & (1u16 << base_register_index) != 0 {
        writeback = false;
    }
    EffectGraphMemoryOperandShape::sequential_register_block_with_addressing(base_register_index, 4, register_list, increment_address, pre_index, writeback)
}

fn thumb_block_memory_register_list(opcode: u16) -> u16 {
    let mut register_list = opcode & 0x00FF;
    if opcode & 0xF000 != 0xC000 && opcode & 0x0100 != 0 {
        register_list |= if opcode & 0x0800 != 0 { 1 << 15 } else { 1 << 14 };
    }
    register_list
}

fn thumb_load_store_operand_shape(opcode: u16) -> EffectGraphMemoryOperandShape {
    if opcode & 0xF800 == 0x4800 {
        return EffectGraphMemoryOperandShape::with_immediate_offset(15, ((opcode >> 8) & 0x7) as u8, 4, u32::from(opcode & 0x00FF) << 2);
    }
    if opcode & 0xF200 == 0x5000 || opcode & 0xF200 == 0x5200 {
        return EffectGraphMemoryOperandShape::register_offset(
            ((opcode >> 3) & 0x7) as u8,
            (opcode & 0x7) as u8,
            ((opcode >> 6) & 0x7) as u8,
            thumb_register_offset_access_byte_width(opcode),
        );
    }
    if opcode & 0xF000 == 0x9000 {
        return EffectGraphMemoryOperandShape::with_immediate_offset(13, ((opcode >> 8) & 0x7) as u8, 4, u32::from(opcode & 0x00FF) << 2);
    }
    if opcode & 0xF000 == 0x8000 {
        return EffectGraphMemoryOperandShape::with_immediate_offset(
            ((opcode >> 3) & 0x7) as u8,
            (opcode & 0x7) as u8,
            2,
            u32::from((opcode >> 6) & 0x001F) << 1,
        );
    }
    if opcode & 0xE000 == 0x6000 {
        let access_byte_width = if opcode & 0x1000 != 0 { 1 } else { 4 };
        let immediate_scale = if access_byte_width == 4 { 2 } else { 0 };
        return EffectGraphMemoryOperandShape::with_immediate_offset(
            ((opcode >> 3) & 0x7) as u8,
            (opcode & 0x7) as u8,
            access_byte_width,
            u32::from((opcode >> 6) & 0x001F) << immediate_scale,
        );
    }
    EffectGraphMemoryOperandShape::none()
}

fn thumb_register_offset_access_byte_width(opcode: u16) -> u8 {
    if opcode & 0xF200 == 0x5200 {
        if opcode & 0x0200 != 0 { 2 } else { 1 }
    } else if opcode & 0x1000 != 0 {
        1
    } else {
        4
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
    use emulation_common_effect_graph_representations::{EffectGraphPreparedExitKind, EffectGraphPreparedMemoryEntryKind, EffectGraphPreparedVectorLaneKind};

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

        let analysis = build_runtime_gba_effect_graph_startup_analysis(&rom_bytes, Some(rom_bytes.len()));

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
