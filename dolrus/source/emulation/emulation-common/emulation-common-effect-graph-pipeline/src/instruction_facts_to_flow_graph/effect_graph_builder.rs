use crate::{
    EffectGraphAuditSummary, EffectGraphBlock, EffectGraphBuildReport, EffectGraphEdgeKind, EffectGraphInstructionClass, EffectGraphInstructionEdges,
    EffectGraphInstructionFacts, EffectGraphMemoryEffectKind, EffectGraphMemoryEffectLayout, EffectGraphMemoryEffectPattern, EffectGraphMemoryOperandShape,
    EffectGraphPipelineParallelism, EffectGraphPipelineStageDescriptor, EffectGraphRepresentationFamily,
};
use common_types::ScratchVec;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphAuditBuildScratch {
    block_start_instruction_slot_markers: ScratchVec<bool>,
    block_start_instruction_slots: ScratchVec<usize>,
    routine_candidate_instruction_slot_markers: ScratchVec<bool>,
    routine_candidate_instruction_slots: ScratchVec<usize>,
    blocks: ScratchVec<EffectGraphBlock>,
}

impl EffectGraphAuditBuildScratch {
    fn reset_markers(
        markers: &mut ScratchVec<bool>,
        instruction_count: usize,
    ) {
        markers.reset_with_default_len(instruction_count);
    }

    fn reset_block_start_markers(
        &mut self,
        instruction_count: usize,
    ) {
        Self::reset_markers(&mut self.block_start_instruction_slot_markers, instruction_count);
        self.block_start_instruction_slots
            .reset_with_min_capacity(instruction_count);
    }

    fn reset_routine_candidate_markers(
        &mut self,
        instruction_count: usize,
    ) {
        Self::reset_markers(&mut self.routine_candidate_instruction_slot_markers, instruction_count);
        self.routine_candidate_instruction_slots
            .reset_with_min_capacity(instruction_count);
    }

    fn freeze_build_report(
        &self,
        summary: EffectGraphAuditSummary,
    ) -> EffectGraphBuildReport {
        EffectGraphBuildReport::new(summary, self.blocks.as_slice().to_vec())
    }
}

pub const fn effect_graph_audit_build_stage() -> EffectGraphPipelineStageDescriptor {
    EffectGraphPipelineStageDescriptor::new(
        EffectGraphRepresentationFamily::InstructionFacts,
        EffectGraphRepresentationFamily::FlowGraph,
        EffectGraphPipelineParallelism::Serial,
    )
}

pub fn build_effect_graph_audit(instruction_facts: Vec<EffectGraphInstructionFacts>) -> EffectGraphBuildReport {
    build_effect_graph_audit_with_seed_addresses(instruction_facts, &[])
}

pub fn build_effect_graph_audit_with_seed_addresses(
    instruction_facts: Vec<EffectGraphInstructionFacts>,
    seed_block_start_addresses: &[u64],
) -> EffectGraphBuildReport {
    let mut scratch = EffectGraphAuditBuildScratch::default();

    build_effect_graph_audit_with_seed_addresses_and_scratch(instruction_facts, seed_block_start_addresses, &mut scratch)
}

pub fn build_effect_graph_audit_with_seed_addresses_and_scratch(
    mut instruction_facts: Vec<EffectGraphInstructionFacts>,
    seed_block_start_addresses: &[u64],
    scratch: &mut EffectGraphAuditBuildScratch,
) -> EffectGraphBuildReport {
    normalize_instruction_facts(&mut instruction_facts);

    build_effect_graph_audit_from_sorted_instruction_facts_with_seed_addresses_and_scratch(&instruction_facts, seed_block_start_addresses, scratch)
}

pub fn build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch(
    instruction_facts: &mut ScratchVec<EffectGraphInstructionFacts>,
    seed_block_start_addresses: &[u64],
    scratch: &mut EffectGraphAuditBuildScratch,
) -> EffectGraphBuildReport {
    normalize_instruction_fact_scratch(instruction_facts);

    build_effect_graph_audit_from_sorted_instruction_facts_with_seed_addresses_and_scratch(instruction_facts.as_slice(), seed_block_start_addresses, scratch)
}

fn build_effect_graph_audit_from_sorted_instruction_facts_with_seed_addresses_and_scratch(
    instruction_facts: &[EffectGraphInstructionFacts],
    seed_block_start_addresses: &[u64],
    scratch: &mut EffectGraphAuditBuildScratch,
) -> EffectGraphBuildReport {
    let mut summary = EffectGraphAuditSummary::default();
    summary.set_instruction_count(instruction_facts.len());
    count_instruction_classes(&instruction_facts, &mut summary);

    let address_index = EffectGraphInstructionAddressIndex::new(&instruction_facts);
    collect_block_start_instruction_slots_into_scratch(&instruction_facts, seed_block_start_addresses, &address_index, scratch);
    build_blocks_into_scratch(&instruction_facts, &mut summary, scratch);
    summary.set_block_count(scratch.blocks.len());

    collect_routine_candidate_instruction_slots_into_scratch(&instruction_facts, &address_index, scratch);
    summary.set_routine_candidate_count(scratch.routine_candidate_instruction_slots.len());
    summary.set_loop_candidate_count(summary.back_edge_count());
    estimate_routine_candidates(scratch.routine_candidate_instruction_slots.as_slice(), &instruction_facts, &mut summary);

    scratch.freeze_build_report(summary)
}

fn normalize_instruction_facts(instruction_facts: &mut Vec<EffectGraphInstructionFacts>) {
    if instruction_facts_are_strictly_sorted_by_address(instruction_facts) {
        return;
    }

    instruction_facts.sort_by_key(EffectGraphInstructionFacts::address);
    instruction_facts.dedup_by_key(|instruction| instruction.address());
}

fn normalize_instruction_fact_scratch(instruction_facts: &mut ScratchVec<EffectGraphInstructionFacts>) {
    if instruction_facts_are_strictly_sorted_by_address(instruction_facts.as_slice()) {
        return;
    }

    instruction_facts
        .as_mut_slice()
        .sort_by_key(EffectGraphInstructionFacts::address);
    instruction_facts.dedup_by(|left_instruction, right_instruction| left_instruction.address() == right_instruction.address());
}

fn instruction_facts_are_strictly_sorted_by_address(instruction_facts: &[EffectGraphInstructionFacts]) -> bool {
    instruction_facts
        .windows(2)
        .all(|window| window[0].address() < window[1].address())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EffectGraphInstructionAddressIndex {
    Dense {
        base_address: u64,
        instruction_byte_len: u8,
        instruction_count: usize,
    },
    Sparse,
}

impl EffectGraphInstructionAddressIndex {
    fn new(instruction_facts: &[EffectGraphInstructionFacts]) -> Self {
        let Some(first_instruction) = instruction_facts.first() else {
            return Self::Sparse;
        };
        let instruction_byte_len = first_instruction.byte_len();
        if instruction_byte_len == 0 {
            return Self::Sparse;
        }

        let base_address = first_instruction.address();
        let mut next_address = base_address;
        for instruction in instruction_facts {
            if instruction.byte_len() != instruction_byte_len || instruction.address() != next_address {
                return Self::Sparse;
            }
            let Some(address) = next_address.checked_add(instruction_byte_len as u64) else {
                return Self::Sparse;
            };
            next_address = address;
        }

        Self::Dense {
            base_address,
            instruction_byte_len,
            instruction_count: instruction_facts.len(),
        }
    }

    fn instruction_index_for_address(
        self,
        instruction_facts: &[EffectGraphInstructionFacts],
        address: u64,
    ) -> Option<usize> {
        match self {
            Self::Dense {
                base_address,
                instruction_byte_len,
                instruction_count,
            } => {
                let byte_offset = address.checked_sub(base_address)?;
                let instruction_byte_len = instruction_byte_len as u64;
                if byte_offset % instruction_byte_len != 0 {
                    return None;
                }
                let instruction_index = usize::try_from(byte_offset / instruction_byte_len).ok()?;
                if instruction_index < instruction_count {
                    debug_assert_eq!(instruction_facts[instruction_index].address(), address);
                    Some(instruction_index)
                } else {
                    None
                }
            }
            Self::Sparse => instruction_index_for_address_sparse(instruction_facts, address),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct EffectGraphMemoryEffectClassification {
    pattern: EffectGraphMemoryEffectPattern,
    layout: EffectGraphMemoryEffectLayout,
}

impl EffectGraphMemoryEffectClassification {
    const fn new(
        pattern: EffectGraphMemoryEffectPattern,
        layout: EffectGraphMemoryEffectLayout,
    ) -> Self {
        Self { pattern, layout }
    }

    const fn none() -> Self {
        Self::new(EffectGraphMemoryEffectPattern::None, EffectGraphMemoryEffectLayout::none())
    }

    const fn generic() -> Self {
        Self::new(EffectGraphMemoryEffectPattern::GenericMemoryEffect, EffectGraphMemoryEffectLayout::none())
    }
}

fn count_instruction_classes(
    instruction_facts: &[EffectGraphInstructionFacts],
    summary: &mut EffectGraphAuditSummary,
) {
    for instruction in instruction_facts {
        match instruction.class() {
            EffectGraphInstructionClass::RegisterOnly => summary.increment_register_only_instruction_count(),
            EffectGraphInstructionClass::MemoryRead => summary.increment_memory_read_instruction_count(),
            EffectGraphInstructionClass::MemoryWrite => summary.increment_memory_write_instruction_count(),
            EffectGraphInstructionClass::BlockMemory => summary.increment_block_memory_instruction_count(),
            EffectGraphInstructionClass::System => summary.increment_system_instruction_count(),
            EffectGraphInstructionClass::Unknown => summary.increment_unknown_instruction_count(),
            EffectGraphInstructionClass::Branch | EffectGraphInstructionClass::Call | EffectGraphInstructionClass::Return => {}
        }

        let memory_effect_kind = instruction.memory_effect_kind();
        if memory_effect_kind.is_block_effect() {
            if memory_effect_kind.is_read_effect() {
                summary.increment_block_memory_read_instruction_count();
            }
            if memory_effect_kind.is_write_effect() {
                summary.increment_block_memory_write_instruction_count();
            }
        }
    }
}

fn collect_block_start_instruction_slots_into_scratch(
    instruction_facts: &[EffectGraphInstructionFacts],
    seed_block_start_addresses: &[u64],
    address_index: &EffectGraphInstructionAddressIndex,
    scratch: &mut EffectGraphAuditBuildScratch,
) {
    scratch.reset_block_start_markers(instruction_facts.len());
    if instruction_facts.is_empty() {
        return;
    }
    mark_block_start_instruction_slot(scratch, 0);

    for seed_address in seed_block_start_addresses {
        if let Some(instruction_index) = address_index.instruction_index_for_address(instruction_facts, *seed_address) {
            mark_block_start_instruction_slot(scratch, instruction_index);
        }
    }

    for instruction in instruction_facts {
        if starts_new_block_after_instruction(instruction) {
            if let Some(fallthrough_address) = instruction.fallthrough_address() {
                if let Some(instruction_index) = address_index.instruction_index_for_address(instruction_facts, fallthrough_address) {
                    mark_block_start_instruction_slot(scratch, instruction_index);
                }
            }
        }

        for edge in instruction.edges() {
            if let Some(target_address) = edge.target_address() {
                if let Some(instruction_index) = address_index.instruction_index_for_address(instruction_facts, target_address) {
                    mark_block_start_instruction_slot(scratch, instruction_index);
                }
            }
        }
    }

    if scratch.block_start_instruction_slots.len() > 1 {
        scratch
            .block_start_instruction_slots
            .as_mut_slice()
            .sort_unstable();
    }
}

fn mark_block_start_instruction_slot(
    scratch: &mut EffectGraphAuditBuildScratch,
    instruction_index: usize,
) {
    let Some(is_marked) = scratch
        .block_start_instruction_slot_markers
        .as_mut_slice()
        .get_mut(instruction_index)
    else {
        return;
    };
    if !*is_marked {
        *is_marked = true;
        scratch.block_start_instruction_slots.push(instruction_index);
    }
}

fn instruction_index_for_address_sparse(
    instruction_facts: &[EffectGraphInstructionFacts],
    address: u64,
) -> Option<usize> {
    instruction_facts
        .binary_search_by_key(&address, EffectGraphInstructionFacts::address)
        .ok()
}

fn starts_new_block_after_instruction(instruction: &EffectGraphInstructionFacts) -> bool {
    !instruction.edges().is_empty() || instruction.has_terminal_edge()
}

fn build_blocks_into_scratch(
    instruction_facts: &[EffectGraphInstructionFacts],
    summary: &mut EffectGraphAuditSummary,
    scratch: &mut EffectGraphAuditBuildScratch,
) {
    let block_start_instruction_slots = scratch.block_start_instruction_slots.as_slice();
    scratch
        .blocks
        .reset_with_min_capacity(block_start_instruction_slots.len());

    for (block_start_slot, block_start_instruction_slot) in block_start_instruction_slots.iter().copied().enumerate() {
        let mut instruction_index = block_start_instruction_slot;
        let next_block_start_instruction_slot = block_start_instruction_slots
            .get(block_start_slot.saturating_add(1))
            .copied()
            .unwrap_or(instruction_facts.len());
        let Some(start_instruction) = instruction_facts.get(instruction_index) else {
            continue;
        };

        let block_start = start_instruction.address();
        let mut block_end = start_instruction.end_address();
        let mut instruction_count = 0usize;
        let mut memory_effect_instruction_count = 0usize;
        let mut outgoing_edges = EffectGraphInstructionEdges::empty();
        let mut has_memory_effect = false;
        let mut memory_effect_kind_mask = 0u8;
        let mut memory_effect_register_mask = 0u16;
        let mut first_memory_effect_address = None;
        let mut last_memory_effect_address = None;
        let mut first_block_memory_effect_address = None;
        let mut is_optimizable_candidate = true;
        let mut block_end_instruction_slot_exclusive = instruction_index;

        while instruction_index < instruction_facts.len() {
            let instruction = &instruction_facts[instruction_index];
            if instruction_count > 0 && instruction_index >= next_block_start_instruction_slot {
                break;
            }

            instruction_count = instruction_count.saturating_add(1);
            block_end_instruction_slot_exclusive = instruction_index.saturating_add(1);
            block_end = instruction.end_address();
            if instruction.class().is_memory_effect() {
                has_memory_effect = true;
                memory_effect_instruction_count = memory_effect_instruction_count.saturating_add(1);
                memory_effect_kind_mask |= instruction.memory_effect_kind().effect_mask();
                memory_effect_register_mask |= instruction.memory_operand_shape().register_mask();
                first_memory_effect_address.get_or_insert(instruction.address());
                last_memory_effect_address = Some(instruction.address());
                if instruction.class() == EffectGraphInstructionClass::BlockMemory {
                    first_block_memory_effect_address.get_or_insert(instruction.address());
                }
            }
            is_optimizable_candidate &= instruction.class().is_optimizable_candidate();
            outgoing_edges.extend_from_slice(instruction.edges());

            if ends_block(instruction) {
                break;
            }

            let Some(next_address) = instruction.fallthrough_address() else {
                break;
            };
            let next_instruction_index = instruction_index + 1;
            let Some(next_instruction) = instruction_facts.get(next_instruction_index) else {
                break;
            };
            if next_instruction.address() != next_address {
                break;
            }

            instruction_index += 1;
        }

        for edge in outgoing_edges.as_slice() {
            match edge.kind() {
                EffectGraphEdgeKind::Call => summary.increment_call_like_edge_count(),
                EffectGraphEdgeKind::Return => summary.increment_return_like_terminal_count(),
                kind if kind.is_indirect_or_unknown() => summary.increment_indirect_or_unknown_exit_count(),
                _ => {}
            }

            if edge
                .target_address()
                .is_some_and(|target_address| target_address <= block_start)
            {
                summary.increment_back_edge_count();
            }
        }

        if has_memory_effect {
            summary.increment_memory_effect_block_count();
        }
        if instruction_count > 1 && is_optimizable_candidate {
            summary.increment_straight_line_optimizable_block_count();
        }

        let memory_effect_classification = classify_memory_effect_pattern(
            &instruction_facts[block_start_instruction_slot..block_end_instruction_slot_exclusive],
            has_memory_effect,
            memory_effect_kind_mask,
            is_optimizable_candidate,
        );

        scratch.blocks.push(EffectGraphBlock::new(
            block_start,
            block_end,
            instruction_count,
            memory_effect_instruction_count,
            outgoing_edges,
            has_memory_effect,
            memory_effect_kind_mask,
            memory_effect_register_mask,
            memory_effect_classification.pattern,
            memory_effect_classification.layout,
            first_memory_effect_address,
            last_memory_effect_address,
            first_block_memory_effect_address,
            instruction_count > 1 && is_optimizable_candidate,
        ));
    }
}

fn classify_memory_effect_pattern(
    block_instructions: &[EffectGraphInstructionFacts],
    has_memory_effect: bool,
    memory_effect_kind_mask: u8,
    is_straight_line_optimizable_candidate: bool,
) -> EffectGraphMemoryEffectClassification {
    if !has_memory_effect {
        return EffectGraphMemoryEffectClassification::none();
    }
    if !is_straight_line_optimizable_candidate {
        if let Some(classification) = classify_single_direct_memory_effect_pattern(block_instructions, memory_effect_kind_mask) {
            return classification;
        }
        return EffectGraphMemoryEffectClassification::generic();
    }
    if memory_effect_kind_mask & EffectGraphMemoryEffectKind::block_mask() != 0 {
        return classify_block_memory_effect_pattern(block_instructions);
    }
    let has_read = memory_effect_kind_mask & EffectGraphMemoryEffectKind::read_mask() != 0;
    let has_write = memory_effect_kind_mask & EffectGraphMemoryEffectKind::write_mask() != 0;
    if has_write && !has_read {
        classify_write_only_memory_effect_pattern(block_instructions)
    } else if has_read && has_write {
        classify_copy_memory_effect_pattern(block_instructions)
    } else {
        classify_read_only_memory_effect_pattern(block_instructions)
    }
}

fn classify_single_direct_memory_effect_pattern(
    block_instructions: &[EffectGraphInstructionFacts],
    memory_effect_kind_mask: u8,
) -> Option<EffectGraphMemoryEffectClassification> {
    if block_instructions.len() != 1 || memory_effect_kind_mask & EffectGraphMemoryEffectKind::block_mask() != 0 {
        return None;
    }
    let instruction = &block_instructions[0];
    let shape = instruction.memory_operand_shape();
    match instruction.class() {
        EffectGraphInstructionClass::MemoryRead => {
            if !copy_candidate_operand_shape_is_plain(shape) {
                return None;
            }
            let (Some(base_register_index), Some(data_register_index)) = (shape.base_register_index(), shape.data_register_index()) else {
                return None;
            };
            Some(EffectGraphMemoryEffectClassification::new(
                EffectGraphMemoryEffectPattern::GenericMemoryEffect,
                EffectGraphMemoryEffectLayout::direct_read(base_register_index, data_register_index, shape.access_byte_width(), shape.immediate_offset()),
            ))
        }
        EffectGraphInstructionClass::MemoryWrite => {
            if !shape.is_known() || shape.index_register_index().is_some() || shape.access_count() != 1 {
                return None;
            }
            let (Some(base_register_index), Some(data_register_index)) = (shape.base_register_index(), shape.data_register_index()) else {
                return None;
            };
            Some(EffectGraphMemoryEffectClassification::new(
                EffectGraphMemoryEffectPattern::GenericMemoryEffect,
                EffectGraphMemoryEffectLayout::direct_write(base_register_index, data_register_index, shape.access_byte_width(), shape.immediate_offset()),
            ))
        }
        _ => None,
    }
}

fn classify_block_memory_effect_pattern(block_instructions: &[EffectGraphInstructionFacts]) -> EffectGraphMemoryEffectClassification {
    for instruction in block_instructions {
        if instruction.class() != EffectGraphInstructionClass::BlockMemory {
            continue;
        }

        let shape = instruction.memory_operand_shape();
        let Some(base_register_index) = shape.base_register_index() else {
            return EffectGraphMemoryEffectClassification::new(EffectGraphMemoryEffectPattern::BlockMemoryCandidate, EffectGraphMemoryEffectLayout::none());
        };
        if !shape.is_known() {
            return EffectGraphMemoryEffectClassification::new(EffectGraphMemoryEffectPattern::BlockMemoryCandidate, EffectGraphMemoryEffectLayout::none());
        }

        return EffectGraphMemoryEffectClassification::new(
            EffectGraphMemoryEffectPattern::BlockMemoryCandidate,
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
        );
    }

    EffectGraphMemoryEffectClassification::generic()
}

fn classify_write_only_memory_effect_pattern(block_instructions: &[EffectGraphInstructionFacts]) -> EffectGraphMemoryEffectClassification {
    let mut write_count = 0usize;
    let mut expected_offset = 0u32;
    let mut base_register_index = None;
    let mut data_register_index = None;
    let mut access_byte_width = 0u8;
    let mut first_offset = 0u32;
    let mut data_register_mask = 0u16;
    let mut ordered_data_register_slots = 0u64;
    let mut saw_varying_data_register = false;

    for instruction in block_instructions {
        if instruction.class() != EffectGraphInstructionClass::MemoryWrite {
            continue;
        }

        let shape = instruction.memory_operand_shape();
        if !shape.is_known() || shape.index_register_index().is_some() || shape.access_count() != 1 {
            return EffectGraphMemoryEffectClassification::generic();
        }
        let Some(current_data_register_index) = shape.data_register_index() else {
            return EffectGraphMemoryEffectClassification::generic();
        };
        if write_count >= 16 {
            return EffectGraphMemoryEffectClassification::generic();
        }
        if write_count == 0 {
            base_register_index = shape.base_register_index();
            data_register_index = Some(current_data_register_index);
            access_byte_width = shape.access_byte_width();
            expected_offset = shape.immediate_offset();
            first_offset = shape.immediate_offset();
        }
        if shape.base_register_index() != base_register_index || shape.access_byte_width() != access_byte_width || shape.immediate_offset() != expected_offset {
            return EffectGraphMemoryEffectClassification::generic();
        }
        if Some(current_data_register_index) != data_register_index {
            saw_varying_data_register = true;
        }
        data_register_mask |= 1u16 << current_data_register_index;
        ordered_data_register_slots |= u64::from(current_data_register_index) << (write_count * 4);

        write_count = write_count.saturating_add(1);
        expected_offset = expected_offset.saturating_add(u32::from(access_byte_width));
    }

    if write_count == 0 {
        EffectGraphMemoryEffectClassification::generic()
    } else if write_count == 1 {
        let (Some(base_register_index), Some(data_register_index)) = (base_register_index, data_register_index) else {
            return EffectGraphMemoryEffectClassification::generic();
        };
        EffectGraphMemoryEffectClassification::new(
            EffectGraphMemoryEffectPattern::GenericMemoryEffect,
            EffectGraphMemoryEffectLayout::direct_write(base_register_index, data_register_index, access_byte_width, first_offset),
        )
    } else if saw_varying_data_register {
        let Some(base_register_index) = base_register_index else {
            return EffectGraphMemoryEffectClassification::generic();
        };
        EffectGraphMemoryEffectClassification::new(
            EffectGraphMemoryEffectPattern::TableInitCandidate,
            EffectGraphMemoryEffectLayout::table_init(
                base_register_index,
                data_register_mask,
                ordered_data_register_slots,
                access_byte_width,
                write_count as u32,
                first_offset,
            ),
        )
    } else {
        let (Some(base_register_index), Some(data_register_index)) = (base_register_index, data_register_index) else {
            return EffectGraphMemoryEffectClassification::generic();
        };
        EffectGraphMemoryEffectClassification::new(
            EffectGraphMemoryEffectPattern::FillCandidate,
            EffectGraphMemoryEffectLayout::fill(base_register_index, data_register_index, access_byte_width, write_count as u32, first_offset),
        )
    }
}

fn classify_read_only_memory_effect_pattern(block_instructions: &[EffectGraphInstructionFacts]) -> EffectGraphMemoryEffectClassification {
    let mut read_layout = EffectGraphMemoryEffectLayout::none();
    let mut read_count = 0usize;

    for instruction in block_instructions {
        if instruction.class() != EffectGraphInstructionClass::MemoryRead {
            continue;
        }

        let shape = instruction.memory_operand_shape();
        if !copy_candidate_operand_shape_is_plain(shape) {
            return EffectGraphMemoryEffectClassification::generic();
        }
        let (Some(base_register_index), Some(data_register_index)) = (shape.base_register_index(), shape.data_register_index()) else {
            return EffectGraphMemoryEffectClassification::generic();
        };
        read_count = read_count.saturating_add(1);
        if read_count > 1 {
            return EffectGraphMemoryEffectClassification::generic();
        }
        read_layout = EffectGraphMemoryEffectLayout::direct_read(base_register_index, data_register_index, shape.access_byte_width(), shape.immediate_offset());
    }

    if read_count == 1 {
        EffectGraphMemoryEffectClassification::new(EffectGraphMemoryEffectPattern::GenericMemoryEffect, read_layout)
    } else {
        EffectGraphMemoryEffectClassification::generic()
    }
}

fn classify_copy_memory_effect_pattern(block_instructions: &[EffectGraphInstructionFacts]) -> EffectGraphMemoryEffectClassification {
    let mut pair_count = 0usize;
    let mut pending_read = EffectGraphMemoryOperandShape::none();
    let mut has_pending_read = false;
    let mut read_base_register_index = None;
    let mut write_base_register_index = None;
    let mut data_register_index = None;
    let mut access_byte_width = 0u8;
    let mut expected_read_offset = 0u32;
    let mut expected_write_offset = 0u32;
    let mut first_read_offset = 0u32;
    let mut first_write_offset = 0u32;

    for instruction in block_instructions {
        match instruction.class() {
            EffectGraphInstructionClass::MemoryRead => {
                if has_pending_read {
                    return EffectGraphMemoryEffectClassification::generic();
                }
                let read_shape = instruction.memory_operand_shape();
                if !copy_candidate_operand_shape_is_plain(read_shape) {
                    return EffectGraphMemoryEffectClassification::generic();
                }
                if pair_count == 0 {
                    read_base_register_index = read_shape.base_register_index();
                    data_register_index = read_shape.data_register_index();
                    access_byte_width = read_shape.access_byte_width();
                    expected_read_offset = read_shape.immediate_offset();
                    first_read_offset = read_shape.immediate_offset();
                }
                if read_shape.base_register_index() != read_base_register_index
                    || read_shape.data_register_index() != data_register_index
                    || read_shape.access_byte_width() != access_byte_width
                    || read_shape.immediate_offset() != expected_read_offset
                {
                    return EffectGraphMemoryEffectClassification::generic();
                }
                pending_read = read_shape;
                has_pending_read = true;
            }
            EffectGraphInstructionClass::MemoryWrite => {
                if !has_pending_read {
                    return EffectGraphMemoryEffectClassification::generic();
                }
                let write_shape = instruction.memory_operand_shape();
                if !copy_candidate_operand_shape_is_plain(write_shape)
                    || write_shape.data_register_index() != pending_read.data_register_index()
                    || write_shape.access_byte_width() != access_byte_width
                {
                    return EffectGraphMemoryEffectClassification::generic();
                }
                if pair_count == 0 {
                    write_base_register_index = write_shape.base_register_index();
                    expected_write_offset = write_shape.immediate_offset();
                    first_write_offset = write_shape.immediate_offset();
                }
                if write_shape.base_register_index() != write_base_register_index || write_shape.immediate_offset() != expected_write_offset {
                    return EffectGraphMemoryEffectClassification::generic();
                }

                has_pending_read = false;
                pair_count = pair_count.saturating_add(1);
                expected_read_offset = expected_read_offset.saturating_add(u32::from(access_byte_width));
                expected_write_offset = expected_write_offset.saturating_add(u32::from(access_byte_width));
            }
            _ => {}
        }
    }

    if has_pending_read || pair_count == 0 {
        EffectGraphMemoryEffectClassification::generic()
    } else {
        let (Some(read_base_register_index), Some(write_base_register_index), Some(data_register_index)) =
            (read_base_register_index, write_base_register_index, data_register_index)
        else {
            return EffectGraphMemoryEffectClassification::generic();
        };
        EffectGraphMemoryEffectClassification::new(
            EffectGraphMemoryEffectPattern::CopyCandidate,
            EffectGraphMemoryEffectLayout::copy(
                read_base_register_index,
                write_base_register_index,
                data_register_index,
                access_byte_width,
                pair_count as u32,
                first_read_offset,
                first_write_offset,
            ),
        )
    }
}

fn copy_candidate_operand_shape_is_plain(shape: EffectGraphMemoryOperandShape) -> bool {
    shape.is_known() && shape.index_register_index().is_none() && shape.access_count() == 1
}

fn ends_block(instruction: &EffectGraphInstructionFacts) -> bool {
    instruction.has_terminal_edge()
        || instruction
            .edges()
            .iter()
            .any(|edge| !matches!(edge.kind(), EffectGraphEdgeKind::Fallthrough))
}

fn collect_routine_candidate_instruction_slots_into_scratch(
    instruction_facts: &[EffectGraphInstructionFacts],
    address_index: &EffectGraphInstructionAddressIndex,
    scratch: &mut EffectGraphAuditBuildScratch,
) {
    scratch.reset_routine_candidate_markers(instruction_facts.len());
    if instruction_facts.is_empty() {
        return;
    }
    mark_routine_candidate_instruction_slot(scratch, 0);

    for instruction in instruction_facts {
        for edge in instruction.edges() {
            if edge.kind().is_call_like() {
                if let Some(target_address) = edge.target_address() {
                    if let Some(instruction_index) = address_index.instruction_index_for_address(instruction_facts, target_address) {
                        mark_routine_candidate_instruction_slot(scratch, instruction_index);
                    }
                }
            }
        }
    }

    if scratch.routine_candidate_instruction_slots.len() > 1 {
        scratch
            .routine_candidate_instruction_slots
            .as_mut_slice()
            .sort_unstable();
    }
}

fn mark_routine_candidate_instruction_slot(
    scratch: &mut EffectGraphAuditBuildScratch,
    instruction_index: usize,
) {
    let Some(is_marked) = scratch
        .routine_candidate_instruction_slot_markers
        .as_mut_slice()
        .get_mut(instruction_index)
    else {
        return;
    };
    if !*is_marked {
        *is_marked = true;
        scratch
            .routine_candidate_instruction_slots
            .push(instruction_index);
    }
}

fn estimate_routine_candidates(
    routine_candidate_instruction_slots: &[usize],
    instruction_facts: &[EffectGraphInstructionFacts],
    summary: &mut EffectGraphAuditSummary,
) {
    for routine_candidate_instruction_slot in routine_candidate_instruction_slots {
        let mut instruction_index = *routine_candidate_instruction_slot;
        let mut scanned_instruction_count = 0usize;
        let mut is_optimizable_candidate = true;
        while let Some(instruction) = instruction_facts.get(instruction_index) {
            scanned_instruction_count = scanned_instruction_count.saturating_add(1);
            is_optimizable_candidate &= matches!(
                instruction.class(),
                EffectGraphInstructionClass::RegisterOnly
                    | EffectGraphInstructionClass::MemoryRead
                    | EffectGraphInstructionClass::MemoryWrite
                    | EffectGraphInstructionClass::BlockMemory
                    | EffectGraphInstructionClass::Branch
                    | EffectGraphInstructionClass::Return
            );

            if instruction.has_terminal_edge() || scanned_instruction_count >= 128 {
                break;
            }
            instruction_index += 1;
        }

        if scanned_instruction_count > 1 && is_optimizable_candidate {
            summary.increment_routine_optimizable_candidate_count();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        EffectGraphAuditBuildScratch, EffectGraphEdge, EffectGraphEdgeKind, EffectGraphInstructionClass, EffectGraphInstructionEdges,
        EffectGraphInstructionFacts, EffectGraphMemoryEffectKind, EffectGraphMemoryEffectPattern, EffectGraphMemoryOperandShape,
        EffectGraphPipelineTransitionKind, EffectGraphRepresentationFamily, EffectInstructionSet, build_effect_graph_audit,
        build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch, build_effect_graph_audit_with_seed_addresses,
        build_effect_graph_audit_with_seed_addresses_and_scratch, effect_graph_audit_build_stage,
    };
    use common_types::ScratchVec;

    #[test]
    fn audit_build_stage_is_adjacent_instruction_facts_to_flow_graph() {
        let stage = effect_graph_audit_build_stage();

        assert_eq!(stage.input_family(), EffectGraphRepresentationFamily::InstructionFacts);
        assert_eq!(stage.output_family(), EffectGraphRepresentationFamily::FlowGraph);
        assert_eq!(stage.transition_kind(), EffectGraphPipelineTransitionKind::Adjacent);
        assert!(!stage.should_run_parallel(1024));
    }

    #[test]
    fn straight_line_register_block_is_optimizable_candidate() {
        let report = build_effect_graph_audit(vec![
            register_only(0x1000, Some(0x1002), EffectGraphInstructionEdges::empty()),
            register_only(0x1002, Some(0x1004), EffectGraphInstructionEdges::empty()),
            register_only(0x1004, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        assert_eq!(report.summary().instruction_count(), 3);
        assert_eq!(report.summary().block_count(), 1);
        assert_eq!(report.summary().straight_line_optimizable_block_count(), 1);
        assert_eq!(report.summary().return_like_terminal_count(), 1);
    }

    #[test]
    fn backwards_edge_is_loop_candidate() {
        let report = build_effect_graph_audit(vec![
            register_only(0x2000, Some(0x2002), EffectGraphInstructionEdges::empty()),
            register_only(
                0x2002,
                Some(0x2004),
                EffectGraphInstructionEdges::one(EffectGraphEdge::conditional_branch(0x2000)),
            ),
            register_only(0x2004, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        assert_eq!(report.summary().back_edge_count(), 1);
        assert_eq!(report.summary().loop_candidate_count(), 1);
    }

    #[test]
    fn straight_line_memory_block_records_memory_effect_address_bounds() {
        let report = build_effect_graph_audit(vec![
            register_only(0x2400, Some(0x2402), EffectGraphInstructionEdges::empty()),
            instruction(
                0x2402,
                Some(0x2404),
                EffectGraphInstructionClass::MemoryRead,
                EffectGraphInstructionEdges::empty(),
            ),
            instruction(
                0x2404,
                Some(0x2406),
                EffectGraphInstructionClass::MemoryWrite,
                EffectGraphInstructionEdges::empty(),
            ),
            register_only(0x2406, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        assert_eq!(report.summary().memory_effect_block_count(), 1);
        assert!(report.blocks()[0].has_memory_effect());
        assert_eq!(report.blocks()[0].first_memory_effect_address(), Some(0x2402));
        assert_eq!(report.blocks()[0].last_memory_effect_address(), Some(0x2404));
    }

    #[test]
    fn block_memory_direction_counts_follow_instruction_memory_effect_kind() {
        let report = build_effect_graph_audit(vec![
            EffectGraphInstructionFacts::new_with_memory_effect_and_edges(
                0x2600,
                2,
                EffectInstructionSet::ARM7TDMI_THUMB,
                EffectGraphInstructionClass::BlockMemory,
                EffectGraphMemoryEffectKind::BlockRead,
                Some(0x2602),
                EffectGraphInstructionEdges::empty(),
            ),
            EffectGraphInstructionFacts::new_with_memory_effect_and_edges(
                0x2602,
                2,
                EffectInstructionSet::ARM7TDMI_THUMB,
                EffectGraphInstructionClass::BlockMemory,
                EffectGraphMemoryEffectKind::BlockWrite,
                None,
                EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge()),
            ),
        ]);

        assert_eq!(report.summary().block_memory_instruction_count(), 2);
        assert_eq!(report.summary().block_memory_read_instruction_count(), 1);
        assert_eq!(report.summary().block_memory_write_instruction_count(), 1);
        assert_eq!(
            report.blocks()[0].memory_effect_kind_mask(),
            EffectGraphMemoryEffectKind::BlockReadWrite.effect_mask()
        );
    }

    #[test]
    fn block_memory_layout_preserves_ordered_register_list() {
        let report = build_effect_graph_audit(vec![
            block_memory(0x2700, Some(0x2702), EffectGraphMemoryEffectKind::BlockWrite, 4, 0b0000_0000_0010_1010),
            register_only(0x2702, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        let block = &report.blocks()[0];
        assert_eq!(block.memory_effect_pattern(), EffectGraphMemoryEffectPattern::BlockMemoryCandidate);
        assert_eq!(block.memory_effect_register_mask(), (1u16 << 1) | (1u16 << 3) | (1u16 << 4) | (1u16 << 5));
        let layout = block.memory_effect_layout();
        assert!(layout.is_block_effect());
        assert!(layout.is_write_effect());
        assert!(!layout.is_read_effect());
        assert!(layout.block_transfer_increments_address());
        assert!(!layout.block_transfer_pre_indexes());
        assert!(layout.block_transfer_writes_back());
        assert_eq!(layout.destination_base_register_index(), Some(4));
        assert_eq!(layout.data_register_mask(), (1u16 << 1) | (1u16 << 3) | (1u16 << 5));
        assert_eq!(layout.ordered_data_register_index(0), Some(1));
        assert_eq!(layout.ordered_data_register_index(1), Some(3));
        assert_eq!(layout.ordered_data_register_index(2), Some(5));
        assert_eq!(layout.ordered_data_register_index(3), None);
    }

    #[test]
    fn sequential_stores_from_one_register_become_fill_candidate() {
        let report = build_effect_graph_audit(vec![
            memory_write(0x2800, Some(0x2802), 2, 1, 4, 0),
            memory_write(0x2802, Some(0x2804), 2, 1, 4, 4),
            register_only(0x2804, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        assert_eq!(report.blocks()[0].memory_effect_pattern(), EffectGraphMemoryEffectPattern::FillCandidate);
        assert_eq!(report.blocks()[0].memory_effect_register_mask(), (1u16 << 1) | (1u16 << 2));
        assert_eq!(report.blocks()[0].memory_effect_instruction_count(), 2);
    }

    #[test]
    fn sequential_stores_from_varying_registers_become_table_init_candidate() {
        let report = build_effect_graph_audit(vec![
            memory_write(0x2A00, Some(0x2A02), 2, 1, 4, 0),
            memory_write(0x2A02, Some(0x2A04), 2, 3, 4, 4),
            register_only(0x2A04, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        assert_eq!(report.blocks()[0].memory_effect_pattern(), EffectGraphMemoryEffectPattern::TableInitCandidate);
        let layout = report.blocks()[0].memory_effect_layout();
        assert_eq!(layout.ordered_data_register_index(0), Some(1));
        assert_eq!(layout.ordered_data_register_index(1), Some(3));
        assert_eq!(layout.ordered_data_register_index(2), None);
    }

    #[test]
    fn paired_load_store_progression_becomes_copy_candidate() {
        let report = build_effect_graph_audit(vec![
            memory_read(0x2C00, Some(0x2C02), 1, 3, 4, 0),
            memory_write(0x2C02, Some(0x2C04), 2, 3, 4, 0),
            memory_read(0x2C04, Some(0x2C06), 1, 3, 4, 4),
            memory_write(0x2C06, None, 2, 3, 4, 4),
        ]);

        assert_eq!(report.blocks()[0].memory_effect_pattern(), EffectGraphMemoryEffectPattern::CopyCandidate);
    }

    #[test]
    fn single_direct_memory_effect_keeps_known_layout() {
        let report = build_effect_graph_audit(vec![memory_read(0x2E00, None, 2, 1, 4, 4)]);

        let block = &report.blocks()[0];
        assert_eq!(block.memory_effect_pattern(), EffectGraphMemoryEffectPattern::GenericMemoryEffect);
        let layout = block.memory_effect_layout();
        assert!(layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(2));
        assert_eq!(layout.data_register_index(), Some(1));
        assert_eq!(layout.access_byte_width(), 4);
        assert_eq!(layout.source_start_offset(), 4);
    }

    #[test]
    fn call_target_becomes_routine_candidate() {
        let report = build_effect_graph_audit(vec![
            register_only(0x3000, Some(0x3002), EffectGraphInstructionEdges::one(EffectGraphEdge::call(Some(0x3010)))),
            register_only(0x3002, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
            register_only(0x3010, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        assert_eq!(report.summary().routine_candidate_count(), 2);
        assert_eq!(report.summary().call_like_edge_count(), 1);
    }

    #[test]
    fn duplicate_call_targets_share_one_routine_candidate_slot() {
        let report = build_effect_graph_audit(vec![
            register_only(0x3100, Some(0x3102), EffectGraphInstructionEdges::one(EffectGraphEdge::call(Some(0x3120)))),
            register_only(0x3102, Some(0x3104), EffectGraphInstructionEdges::one(EffectGraphEdge::call(Some(0x3120)))),
            register_only(0x3104, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
            register_only(0x3120, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        assert_eq!(report.summary().routine_candidate_count(), 2);
        assert_eq!(report.summary().call_like_edge_count(), 2);
    }

    #[test]
    fn seed_address_splits_a_static_straight_line_block() {
        let report = build_effect_graph_audit_with_seed_addresses(
            vec![
                register_only(0x4000, Some(0x4002), EffectGraphInstructionEdges::empty()),
                register_only(0x4002, Some(0x4004), EffectGraphInstructionEdges::empty()),
                register_only(0x4004, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
            ],
            &[0x4002],
        );

        assert_eq!(report.summary().block_count(), 2);
        assert_eq!(report.blocks()[0].start_address(), 0x4000);
        assert_eq!(report.blocks()[0].end_address_exclusive(), 0x4002);
        assert_eq!(report.blocks()[1].start_address(), 0x4002);
    }

    #[test]
    fn unsorted_seed_addresses_still_emit_blocks_in_instruction_order() {
        let report = build_effect_graph_audit_with_seed_addresses(
            vec![
                register_only(0x4200, Some(0x4202), EffectGraphInstructionEdges::empty()),
                register_only(0x4202, Some(0x4204), EffectGraphInstructionEdges::empty()),
                register_only(0x4204, Some(0x4206), EffectGraphInstructionEdges::empty()),
                register_only(0x4206, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
            ],
            &[0x4204, 0x4202],
        );

        assert_eq!(report.summary().block_count(), 3);
        assert_eq!(report.blocks()[0].start_address(), 0x4200);
        assert_eq!(report.blocks()[1].start_address(), 0x4202);
        assert_eq!(report.blocks()[2].start_address(), 0x4204);
    }

    #[test]
    fn sparse_instruction_addresses_still_split_targets_and_call_candidates() {
        let report = build_effect_graph_audit(vec![
            register_only(0x5000, Some(0x5002), EffectGraphInstructionEdges::one(EffectGraphEdge::call(Some(0x5010)))),
            register_only(0x5002, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
            register_only(0x5010, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        assert_eq!(report.summary().block_count(), 3);
        assert_eq!(report.summary().routine_candidate_count(), 2);
        assert_eq!(report.blocks()[0].start_address(), 0x5000);
        assert_eq!(report.blocks()[1].start_address(), 0x5002);
        assert_eq!(report.blocks()[2].start_address(), 0x5010);
    }

    #[test]
    fn sorted_duplicate_instruction_addresses_are_deduplicated() {
        let report = build_effect_graph_audit(vec![
            register_only(0x6000, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
            register_only(0x6000, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        assert_eq!(report.summary().instruction_count(), 1);
        assert_eq!(report.summary().block_count(), 1);
    }

    #[test]
    fn scratch_backed_audit_build_matches_owned_path() {
        let instruction_facts = vec![
            register_only(0x7000, Some(0x7002), EffectGraphInstructionEdges::empty()),
            memory_write(0x7002, Some(0x7004), 2, 1, 4, 0),
            register_only(0x7004, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ];
        let seed_addresses = [0x7002];
        let expected_report = build_effect_graph_audit_with_seed_addresses(instruction_facts.clone(), &seed_addresses);
        let mut scratch = EffectGraphAuditBuildScratch::default();

        let actual_report = build_effect_graph_audit_with_seed_addresses_and_scratch(instruction_facts, &seed_addresses, &mut scratch);

        assert_eq!(actual_report, expected_report);
    }

    #[test]
    fn instruction_fact_scratch_backed_audit_build_normalizes_in_place() {
        let instruction_facts = vec![
            register_only(0x8004, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
            register_only(0x8000, Some(0x8002), EffectGraphInstructionEdges::empty()),
            memory_write(0x8002, Some(0x8004), 2, 1, 4, 0),
            memory_write(0x8002, Some(0x8004), 2, 1, 4, 0),
        ];
        let seed_addresses = [0x8002];
        let expected_report = build_effect_graph_audit_with_seed_addresses(instruction_facts.clone(), &seed_addresses);
        let mut instruction_fact_scratch = ScratchVec::default();
        instruction_fact_scratch.extend_from_slice(&instruction_facts);
        let mut audit_scratch = EffectGraphAuditBuildScratch::default();

        let actual_report = build_effect_graph_audit_from_instruction_fact_scratch_with_seed_addresses_and_scratch(
            &mut instruction_fact_scratch,
            &seed_addresses,
            &mut audit_scratch,
        );

        assert_eq!(actual_report, expected_report);
        assert_eq!(instruction_fact_scratch.len(), 3);
        assert_eq!(instruction_fact_scratch.as_slice()[0].address(), 0x8000);
        assert_eq!(instruction_fact_scratch.as_slice()[1].address(), 0x8002);
        assert_eq!(instruction_fact_scratch.as_slice()[2].address(), 0x8004);
    }

    fn register_only(
        address: u64,
        fallthrough_address: Option<u64>,
        edges: EffectGraphInstructionEdges,
    ) -> EffectGraphInstructionFacts {
        let class = if edges
            .as_slice()
            .iter()
            .any(|edge| matches!(edge.kind(), EffectGraphEdgeKind::Return))
        {
            EffectGraphInstructionClass::Return
        } else {
            EffectGraphInstructionClass::RegisterOnly
        };
        instruction(address, fallthrough_address, class, edges)
    }

    fn instruction(
        address: u64,
        fallthrough_address: Option<u64>,
        class: EffectGraphInstructionClass,
        edges: EffectGraphInstructionEdges,
    ) -> EffectGraphInstructionFacts {
        EffectGraphInstructionFacts::new_with_edges(address, 2, EffectInstructionSet::ARM7TDMI_THUMB, class, fallthrough_address, edges)
    }

    fn memory_read(
        address: u64,
        fallthrough_address: Option<u64>,
        base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        immediate_offset: u32,
    ) -> EffectGraphInstructionFacts {
        memory_instruction(
            address,
            fallthrough_address,
            EffectGraphInstructionClass::MemoryRead,
            EffectGraphMemoryEffectKind::Read,
            base_register_index,
            data_register_index,
            access_byte_width,
            immediate_offset,
        )
    }

    fn memory_write(
        address: u64,
        fallthrough_address: Option<u64>,
        base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        immediate_offset: u32,
    ) -> EffectGraphInstructionFacts {
        memory_instruction(
            address,
            fallthrough_address,
            EffectGraphInstructionClass::MemoryWrite,
            EffectGraphMemoryEffectKind::Write,
            base_register_index,
            data_register_index,
            access_byte_width,
            immediate_offset,
        )
    }

    fn memory_instruction(
        address: u64,
        fallthrough_address: Option<u64>,
        class: EffectGraphInstructionClass,
        memory_effect_kind: EffectGraphMemoryEffectKind,
        base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        immediate_offset: u32,
    ) -> EffectGraphInstructionFacts {
        EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
            address,
            2,
            EffectInstructionSet::ARM7TDMI_THUMB,
            class,
            memory_effect_kind,
            EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset),
            fallthrough_address,
            EffectGraphInstructionEdges::empty(),
        )
    }

    fn block_memory(
        address: u64,
        fallthrough_address: Option<u64>,
        memory_effect_kind: EffectGraphMemoryEffectKind,
        base_register_index: u8,
        register_list: u16,
    ) -> EffectGraphInstructionFacts {
        EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
            address,
            2,
            EffectInstructionSet::ARM7TDMI_THUMB,
            EffectGraphInstructionClass::BlockMemory,
            memory_effect_kind,
            EffectGraphMemoryOperandShape::sequential_register_block(base_register_index, 4, register_list),
            fallthrough_address,
            EffectGraphInstructionEdges::empty(),
        )
    }
}
