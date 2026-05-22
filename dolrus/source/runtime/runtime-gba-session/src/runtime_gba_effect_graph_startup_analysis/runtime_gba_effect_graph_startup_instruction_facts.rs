use super::{
    GBA_EFFECT_GRAPH_ANALYSIS_RANGE_TARGET_BYTES, GBA_EFFECT_GRAPH_REFINEMENT_MAX_INSTRUCTIONS_PER_SEED, classify_arm_instruction_from_bytes,
    classify_thumb_instruction_from_bytes, gba_effect_graph_independent_range_partitioning,
};
use common_types::ScratchVec;
use emulation_common_effect_graph_representations::{EffectGraphExecutableRegion, EffectGraphInstructionFacts, EffectInstructionSet};
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct RuntimeGbaEffectGraphAnalysisRange {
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

    pub(super) const fn start_byte_offset(self) -> usize {
        self.start_byte_offset
    }

    pub(super) const fn end_byte_offset(self) -> usize {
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
pub(super) struct RuntimeGbaEffectGraphAnalysisRangeScratch {
    arm_ranges: ScratchVec<RuntimeGbaEffectGraphAnalysisRange>,
    pub(super) thumb_ranges: ScratchVec<RuntimeGbaEffectGraphAnalysisRange>,
    instruction_fact_work_ranges: ScratchVec<RuntimeGbaEffectGraphInstructionFactWorkRange>,
}

impl RuntimeGbaEffectGraphAnalysisRangeScratch {
    pub(super) fn reset_linear(
        &mut self,
        rom_region: EffectGraphExecutableRegion<'_>,
    ) {
        collect_linear_instruction_ranges_into_scratch(rom_region, 4, &mut self.arm_ranges);
        collect_linear_instruction_ranges_into_scratch(rom_region, 2, &mut self.thumb_ranges);
        self.reset_instruction_fact_work_ranges();
    }

    pub(super) fn reset_seeded(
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

#[derive(Debug)]
struct RuntimeGbaEffectGraphInstructionFactOutput {
    instruction_set: EffectInstructionSet,
    facts: Box<[EffectGraphInstructionFacts]>,
    fact_capacity: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct RuntimeGbaEffectGraphInstructionFactCapacity {
    arm_fact_capacity: usize,
    thumb_fact_capacity: usize,
}

impl RuntimeGbaEffectGraphInstructionFactOutput {
    fn new(
        instruction_set: EffectInstructionSet,
        facts: Vec<EffectGraphInstructionFacts>,
        fact_capacity: usize,
    ) -> Self {
        Self {
            instruction_set,
            facts: facts.into_boxed_slice(),
            fact_capacity,
        }
    }
}

#[derive(Debug, Default)]
struct RuntimeGbaEffectGraphInstructionFactOutputBatches {
    batches: Box<[RuntimeGbaEffectGraphInstructionFactOutput]>,
    arm_fact_capacity: usize,
    thumb_fact_capacity: usize,
    arm_batch_count: usize,
    thumb_batch_count: usize,
}

impl RuntimeGbaEffectGraphInstructionFactOutputBatches {
    fn from_batches(batches: Box<[RuntimeGbaEffectGraphInstructionFactOutput]>) -> Self {
        let mut capacity = RuntimeGbaEffectGraphInstructionFactCapacity::default();
        let mut arm_batch_count = 0usize;
        let mut thumb_batch_count = 0usize;
        for batch in &batches {
            match batch.instruction_set {
                EffectInstructionSet::ARM7TDMI_ARM => {
                    capacity.arm_fact_capacity = capacity.arm_fact_capacity.saturating_add(batch.fact_capacity);
                    arm_batch_count = arm_batch_count.saturating_add(1);
                }
                EffectInstructionSet::ARM7TDMI_THUMB => {
                    capacity.thumb_fact_capacity = capacity.thumb_fact_capacity.saturating_add(batch.fact_capacity);
                    thumb_batch_count = thumb_batch_count.saturating_add(1);
                }
                _ => {}
            }
        }

        Self {
            batches,
            arm_fact_capacity: capacity.arm_fact_capacity,
            thumb_fact_capacity: capacity.thumb_fact_capacity,
            arm_batch_count,
            thumb_batch_count,
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct RuntimeGbaEffectGraphInstructionFactScratch {
    pub(super) arm_facts: ScratchVec<EffectGraphInstructionFacts>,
    pub(super) thumb_facts: ScratchVec<EffectGraphInstructionFacts>,
}

impl RuntimeGbaEffectGraphInstructionFactScratch {
    fn reset_for_work_ranges(
        &mut self,
        work_ranges: &[RuntimeGbaEffectGraphInstructionFactWorkRange],
        seeded: bool,
    ) {
        let capacity = estimated_instruction_fact_capacity(work_ranges, seeded);
        self.arm_facts
            .reset_with_min_capacity(capacity.arm_fact_capacity);
        self.thumb_facts
            .reset_with_min_capacity(capacity.thumb_fact_capacity);
    }

    fn reset_for_fact_capacity(
        &mut self,
        arm_fact_capacity: usize,
        thumb_fact_capacity: usize,
    ) {
        self.arm_facts.reset_with_min_capacity(arm_fact_capacity);
        self.thumb_facts.reset_with_min_capacity(thumb_fact_capacity);
    }

    fn append_output_batches(
        &mut self,
        output_batches: RuntimeGbaEffectGraphInstructionFactOutputBatches,
    ) {
        self.reset_for_fact_capacity(output_batches.arm_fact_capacity, output_batches.thumb_fact_capacity);
        let mut arm_fact_batches = Vec::with_capacity(output_batches.arm_batch_count);
        let mut thumb_fact_batches = Vec::with_capacity(output_batches.thumb_batch_count);
        for batch in output_batches.batches {
            match batch.instruction_set {
                EffectInstructionSet::ARM7TDMI_ARM => arm_fact_batches.push(batch.facts),
                EffectInstructionSet::ARM7TDMI_THUMB => thumb_fact_batches.push(batch.facts),
                _ => {}
            }
        }

        rayon::join(
            || append_instruction_fact_batches(&mut self.arm_facts, arm_fact_batches),
            || append_instruction_fact_batches(&mut self.thumb_facts, thumb_fact_batches),
        );
    }
}

fn append_instruction_fact_batches(
    facts: &mut ScratchVec<EffectGraphInstructionFacts>,
    fact_batches: Vec<Box<[EffectGraphInstructionFacts]>>,
) {
    for fact_batch in fact_batches {
        facts.extend_from_boxed_slice(fact_batch);
    }
}

pub(super) fn linear_instruction_range_count(
    rom_region: EffectGraphExecutableRegion<'_>,
    instruction_byte_len: usize,
) -> usize {
    let aligned_byte_count = rom_region.current_values().len() & !(instruction_byte_len - 1);
    let target_byte_count = aligned_target_byte_count(instruction_byte_len);
    aligned_byte_count.saturating_add(target_byte_count - 1) / target_byte_count
}

pub(super) fn seeded_instruction_range_count(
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

pub(super) fn collect_linear_instruction_ranges_into_scratch(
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

pub(super) fn collect_parallel_instruction_fact_sets_into_scratch(
    rom_region: EffectGraphExecutableRegion<'_>,
    range_scratch: &RuntimeGbaEffectGraphAnalysisRangeScratch,
    seeded: bool,
    fact_scratch: &mut RuntimeGbaEffectGraphInstructionFactScratch,
) {
    let work_ranges = range_scratch.instruction_fact_work_ranges();
    let rom_bytes = rom_region.current_values();
    if gba_effect_graph_independent_range_partitioning().should_run_parallel(work_ranges.len()) {
        let output_batches = collect_parallel_instruction_fact_output_batches(rom_region.base_address(), rom_bytes, work_ranges, seeded);
        fact_scratch.append_output_batches(output_batches);
    } else {
        fact_scratch.reset_for_work_ranges(work_ranges, seeded);
        for work_range in work_ranges {
            collect_instruction_facts_from_work_range_into_scratch(rom_region.base_address(), rom_bytes, *work_range, seeded, fact_scratch);
        }
    }
}

fn collect_parallel_instruction_fact_output_batches(
    base_address: u64,
    rom_bytes: &[u8],
    work_ranges: &[RuntimeGbaEffectGraphInstructionFactWorkRange],
    seeded: bool,
) -> RuntimeGbaEffectGraphInstructionFactOutputBatches {
    let batches: Vec<RuntimeGbaEffectGraphInstructionFactOutput> = work_ranges
        .par_iter()
        .map(|work_range| collect_instruction_fact_output_from_work_range(base_address, rom_bytes, *work_range, seeded))
        .collect();

    RuntimeGbaEffectGraphInstructionFactOutputBatches::from_batches(batches.into_boxed_slice())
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
    RuntimeGbaEffectGraphInstructionFactOutput::new(
        work_range.instruction_set,
        facts,
        estimated_instruction_fact_capacity_for_work_range(work_range, seeded),
    )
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

fn estimated_instruction_fact_capacity(
    work_ranges: &[RuntimeGbaEffectGraphInstructionFactWorkRange],
    seeded: bool,
) -> RuntimeGbaEffectGraphInstructionFactCapacity {
    let mut capacity = RuntimeGbaEffectGraphInstructionFactCapacity::default();
    for work_range in work_ranges {
        let fact_capacity = estimated_instruction_fact_capacity_for_work_range(*work_range, seeded);
        match work_range.instruction_set {
            EffectInstructionSet::ARM7TDMI_ARM => {
                capacity.arm_fact_capacity = capacity.arm_fact_capacity.saturating_add(fact_capacity);
            }
            EffectInstructionSet::ARM7TDMI_THUMB => {
                capacity.thumb_fact_capacity = capacity.thumb_fact_capacity.saturating_add(fact_capacity);
            }
            _ => {}
        }
    }
    capacity
}

fn estimated_instruction_fact_capacity_for_work_range(
    work_range: RuntimeGbaEffectGraphInstructionFactWorkRange,
    seeded: bool,
) -> usize {
    if seeded {
        return GBA_EFFECT_GRAPH_REFINEMENT_MAX_INSTRUCTIONS_PER_SEED;
    }

    work_range
        .range
        .end_byte_offset()
        .saturating_sub(work_range.range.start_byte_offset())
        / work_range.instruction_byte_len
}

#[cfg(test)]
mod tests {
    use super::{
        RuntimeGbaEffectGraphAnalysisRange, RuntimeGbaEffectGraphInstructionFactOutput, RuntimeGbaEffectGraphInstructionFactOutputBatches,
        RuntimeGbaEffectGraphInstructionFactWorkRange, estimated_instruction_fact_capacity_for_work_range,
    };
    use emulation_common_effect_graph_representations::{EffectGraphInstructionFacts, EffectInstructionSet};

    #[test]
    fn instruction_fact_output_batches_reduce_capacity_from_worker_outputs() {
        let batches = RuntimeGbaEffectGraphInstructionFactOutputBatches::from_batches(Box::new([
            RuntimeGbaEffectGraphInstructionFactOutput::new(EffectInstructionSet::ARM7TDMI_ARM, vec![EffectGraphInstructionFacts::default()], 4),
            RuntimeGbaEffectGraphInstructionFactOutput::new(
                EffectInstructionSet::ARM7TDMI_THUMB,
                vec![
                    EffectGraphInstructionFacts::default(),
                    EffectGraphInstructionFacts::default(),
                ],
                7,
            ),
        ]));

        assert_eq!(batches.arm_fact_capacity, 4);
        assert_eq!(batches.thumb_fact_capacity, 7);
        assert_eq!(batches.arm_batch_count, 1);
        assert_eq!(batches.thumb_batch_count, 1);
    }

    #[test]
    fn instruction_fact_capacity_for_work_range_matches_instruction_width() {
        let work_range =
            RuntimeGbaEffectGraphInstructionFactWorkRange::new(EffectInstructionSet::ARM7TDMI_THUMB, RuntimeGbaEffectGraphAnalysisRange::new(8, 24), 2);

        assert_eq!(estimated_instruction_fact_capacity_for_work_range(work_range, false), 8);
    }
}

pub(super) fn local_offset_for_seed(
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
