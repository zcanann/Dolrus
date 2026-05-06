use crate::{
    EffectGraphAuditSummary,
    effect_graph_instruction::{EffectGraphEdge, EffectGraphEdgeKind, EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectGraphBlock {
    start_address: u64,
    end_address_exclusive: u64,
    instruction_count: usize,
    outgoing_edges: EffectGraphInstructionEdges,
    has_memory_effect: bool,
    first_memory_effect_address_plus_one: u64,
    is_straight_line_optimizable_candidate: bool,
}

impl EffectGraphBlock {
    const fn new(
        start_address: u64,
        end_address_exclusive: u64,
        instruction_count: usize,
        outgoing_edges: EffectGraphInstructionEdges,
        has_memory_effect: bool,
        first_memory_effect_address: Option<u64>,
        is_straight_line_optimizable_candidate: bool,
    ) -> Self {
        Self {
            start_address,
            end_address_exclusive,
            instruction_count,
            outgoing_edges,
            has_memory_effect,
            first_memory_effect_address_plus_one: pack_optional_address(first_memory_effect_address),
            is_straight_line_optimizable_candidate,
        }
    }

    pub const fn start_address(&self) -> u64 {
        self.start_address
    }

    pub const fn end_address_exclusive(&self) -> u64 {
        self.end_address_exclusive
    }

    pub const fn instruction_count(&self) -> usize {
        self.instruction_count
    }

    pub fn outgoing_edges(&self) -> &[EffectGraphEdge] {
        self.outgoing_edges.as_slice()
    }

    pub const fn has_memory_effect(&self) -> bool {
        self.has_memory_effect
    }

    pub const fn first_memory_effect_address(&self) -> Option<u64> {
        unpack_optional_address(self.first_memory_effect_address_plus_one)
    }

    pub const fn is_straight_line_optimizable_candidate(&self) -> bool {
        self.is_straight_line_optimizable_candidate
    }
}

const fn pack_optional_address(address: Option<u64>) -> u64 {
    match address {
        Some(address) => address.wrapping_add(1),
        None => 0,
    }
}

const fn unpack_optional_address(address_plus_one: u64) -> Option<u64> {
    if address_plus_one == 0 {
        None
    } else {
        Some(address_plus_one.wrapping_sub(1))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectGraphBuildReport {
    summary: EffectGraphAuditSummary,
    blocks: Vec<EffectGraphBlock>,
}

impl EffectGraphBuildReport {
    const fn new(
        summary: EffectGraphAuditSummary,
        blocks: Vec<EffectGraphBlock>,
    ) -> Self {
        Self { summary, blocks }
    }

    pub const fn summary(&self) -> &EffectGraphAuditSummary {
        &self.summary
    }

    pub fn blocks(&self) -> &[EffectGraphBlock] {
        &self.blocks
    }
}

pub fn build_effect_graph_audit(instruction_facts: Vec<EffectGraphInstructionFacts>) -> EffectGraphBuildReport {
    build_effect_graph_audit_with_seed_addresses(instruction_facts, &[])
}

pub fn build_effect_graph_audit_with_seed_addresses(
    mut instruction_facts: Vec<EffectGraphInstructionFacts>,
    seed_block_start_addresses: &[u64],
) -> EffectGraphBuildReport {
    instruction_facts.sort_by_key(EffectGraphInstructionFacts::address);
    instruction_facts.dedup_by_key(|instruction| instruction.address());

    let mut summary = EffectGraphAuditSummary::default();
    summary.set_instruction_count(instruction_facts.len());
    count_instruction_classes(&instruction_facts, &mut summary);

    let block_start_addresses = block_start_addresses(&instruction_facts, seed_block_start_addresses);
    let blocks = build_blocks(&instruction_facts, &block_start_addresses, &mut summary);
    summary.set_block_count(blocks.len());

    let routine_candidate_addresses = routine_candidate_addresses(&instruction_facts);
    summary.set_routine_candidate_count(routine_candidate_addresses.len());
    summary.set_loop_candidate_count(summary.back_edge_count());
    estimate_routine_candidates(&routine_candidate_addresses, &instruction_facts, &mut summary);

    EffectGraphBuildReport::new(summary, blocks)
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
    }
}

fn block_start_addresses(
    instruction_facts: &[EffectGraphInstructionFacts],
    seed_block_start_addresses: &[u64],
) -> Vec<u64> {
    let mut block_starts = Vec::with_capacity(seed_block_start_addresses.len().saturating_add(1));
    if let Some(first_instruction) = instruction_facts.first() {
        block_starts.push(first_instruction.address());
    }

    for seed_address in seed_block_start_addresses {
        if instruction_index_for_address(instruction_facts, *seed_address).is_some() {
            block_starts.push(*seed_address);
        }
    }

    for instruction in instruction_facts {
        if starts_new_block_after_instruction(instruction) {
            if let Some(fallthrough_address) = instruction.fallthrough_address() {
                if instruction_index_for_address(instruction_facts, fallthrough_address).is_some() {
                    block_starts.push(fallthrough_address);
                }
            }
        }

        for edge in instruction.edges() {
            if let Some(target_address) = edge.target_address() {
                if instruction_index_for_address(instruction_facts, target_address).is_some() {
                    block_starts.push(target_address);
                }
            }
        }
    }

    block_starts.sort_unstable();
    block_starts.dedup();
    block_starts
}

fn instruction_index_for_address(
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

fn build_blocks(
    instruction_facts: &[EffectGraphInstructionFacts],
    block_start_addresses: &[u64],
    summary: &mut EffectGraphAuditSummary,
) -> Vec<EffectGraphBlock> {
    let block_start_instruction_slots = block_start_instruction_slots(instruction_facts, block_start_addresses);
    let mut blocks = Vec::with_capacity(block_start_instruction_slots.len());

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
        let mut outgoing_edges = EffectGraphInstructionEdges::empty();
        let mut has_memory_effect = false;
        let mut first_memory_effect_address = None;
        let mut is_optimizable_candidate = true;

        while instruction_index < instruction_facts.len() {
            let instruction = &instruction_facts[instruction_index];
            if instruction_count > 0 && instruction_index >= next_block_start_instruction_slot {
                break;
            }

            instruction_count = instruction_count.saturating_add(1);
            block_end = instruction.end_address();
            if instruction.class().is_memory_effect() {
                has_memory_effect = true;
                first_memory_effect_address.get_or_insert(instruction.address());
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

        blocks.push(EffectGraphBlock::new(
            block_start,
            block_end,
            instruction_count,
            outgoing_edges,
            has_memory_effect,
            first_memory_effect_address,
            instruction_count > 1 && is_optimizable_candidate,
        ));
    }

    blocks
}

fn block_start_instruction_slots(
    instruction_facts: &[EffectGraphInstructionFacts],
    block_start_addresses: &[u64],
) -> Vec<usize> {
    let mut block_start_instruction_slots = Vec::with_capacity(block_start_addresses.len());
    for address in block_start_addresses {
        if let Some(instruction_index) = instruction_index_for_address(instruction_facts, *address) {
            block_start_instruction_slots.push(instruction_index);
        }
    }
    block_start_instruction_slots
}

fn ends_block(instruction: &EffectGraphInstructionFacts) -> bool {
    instruction.has_terminal_edge()
        || instruction
            .edges()
            .iter()
            .any(|edge| !matches!(edge.kind(), EffectGraphEdgeKind::Fallthrough))
}

fn routine_candidate_addresses(instruction_facts: &[EffectGraphInstructionFacts]) -> Vec<u64> {
    let routine_candidate_capacity = if instruction_facts.is_empty() { 0 } else { 1 };
    let mut routine_candidate_addresses = Vec::with_capacity(routine_candidate_capacity);
    if let Some(first_instruction) = instruction_facts.first() {
        routine_candidate_addresses.push(first_instruction.address());
    }

    for instruction in instruction_facts {
        for edge in instruction.edges() {
            if edge.kind().is_call_like() {
                if let Some(target_address) = edge.target_address() {
                    routine_candidate_addresses.push(target_address);
                }
            }
        }
    }

    routine_candidate_addresses.sort_unstable();
    routine_candidate_addresses.dedup();
    routine_candidate_addresses
}

fn estimate_routine_candidates(
    routine_candidate_addresses: &[u64],
    instruction_facts: &[EffectGraphInstructionFacts],
    summary: &mut EffectGraphAuditSummary,
) {
    for routine_address in routine_candidate_addresses {
        let Some(mut instruction_index) = instruction_index_for_address(instruction_facts, *routine_address) else {
            continue;
        };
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
        EffectGraphEdge, EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts, EffectInstructionSet, build_effect_graph_audit,
        build_effect_graph_audit_with_seed_addresses, effect_graph_instruction::EffectGraphEdgeKind,
    };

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
    fn straight_line_memory_block_records_first_memory_effect_address() {
        let report = build_effect_graph_audit(vec![
            register_only(0x2400, Some(0x2402), EffectGraphInstructionEdges::empty()),
            instruction(
                0x2402,
                Some(0x2404),
                EffectGraphInstructionClass::MemoryRead,
                EffectGraphInstructionEdges::empty(),
            ),
            register_only(0x2404, None, EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge())),
        ]);

        assert_eq!(report.summary().memory_effect_block_count(), 1);
        assert!(report.blocks()[0].has_memory_effect());
        assert_eq!(report.blocks()[0].first_memory_effect_address(), Some(0x2402));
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
}
