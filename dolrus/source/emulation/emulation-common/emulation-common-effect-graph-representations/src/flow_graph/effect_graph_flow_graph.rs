use crate::{EffectGraphAuditSummary, EffectGraphEdge, EffectGraphInstructionEdges, EffectGraphMemoryEffectLayout, EffectGraphMemoryEffectPattern};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectGraphBlock {
    start_address: u64,
    end_address_exclusive: u64,
    instruction_count: usize,
    memory_effect_instruction_count: usize,
    outgoing_edges: EffectGraphInstructionEdges,
    has_memory_effect: bool,
    memory_effect_kind_mask: u8,
    memory_effect_register_mask: u16,
    memory_effect_pattern: EffectGraphMemoryEffectPattern,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    first_memory_effect_address_plus_one: u64,
    last_memory_effect_address_plus_one: u64,
    first_block_memory_effect_address_plus_one: u64,
    is_straight_line_optimizable_candidate: bool,
}

impl Default for EffectGraphBlock {
    fn default() -> Self {
        Self::new(
            0,
            0,
            0,
            0,
            EffectGraphInstructionEdges::empty(),
            false,
            0,
            0,
            EffectGraphMemoryEffectPattern::None,
            EffectGraphMemoryEffectLayout::none(),
            None,
            None,
            None,
            false,
        )
    }
}

impl EffectGraphBlock {
    pub const fn new(
        start_address: u64,
        end_address_exclusive: u64,
        instruction_count: usize,
        memory_effect_instruction_count: usize,
        outgoing_edges: EffectGraphInstructionEdges,
        has_memory_effect: bool,
        memory_effect_kind_mask: u8,
        memory_effect_register_mask: u16,
        memory_effect_pattern: EffectGraphMemoryEffectPattern,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        first_memory_effect_address: Option<u64>,
        last_memory_effect_address: Option<u64>,
        first_block_memory_effect_address: Option<u64>,
        is_straight_line_optimizable_candidate: bool,
    ) -> Self {
        Self {
            start_address,
            end_address_exclusive,
            instruction_count,
            memory_effect_instruction_count,
            outgoing_edges,
            has_memory_effect,
            memory_effect_kind_mask,
            memory_effect_register_mask,
            memory_effect_pattern,
            memory_effect_layout,
            first_memory_effect_address_plus_one: pack_optional_address(first_memory_effect_address),
            last_memory_effect_address_plus_one: pack_optional_address(last_memory_effect_address),
            first_block_memory_effect_address_plus_one: pack_optional_address(first_block_memory_effect_address),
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

    pub const fn memory_effect_instruction_count(&self) -> usize {
        self.memory_effect_instruction_count
    }

    pub fn outgoing_edges(&self) -> &[EffectGraphEdge] {
        self.outgoing_edges.as_slice()
    }

    pub const fn has_memory_effect(&self) -> bool {
        self.has_memory_effect
    }

    pub const fn memory_effect_kind_mask(&self) -> u8 {
        self.memory_effect_kind_mask
    }

    pub const fn memory_effect_register_mask(&self) -> u16 {
        self.memory_effect_register_mask
    }

    pub const fn memory_effect_pattern(&self) -> EffectGraphMemoryEffectPattern {
        self.memory_effect_pattern
    }

    pub const fn memory_effect_layout(&self) -> EffectGraphMemoryEffectLayout {
        self.memory_effect_layout
    }

    pub const fn first_memory_effect_address(&self) -> Option<u64> {
        unpack_optional_address(self.first_memory_effect_address_plus_one)
    }

    pub const fn last_memory_effect_address(&self) -> Option<u64> {
        unpack_optional_address(self.last_memory_effect_address_plus_one)
    }

    pub const fn first_block_memory_effect_address(&self) -> Option<u64> {
        unpack_optional_address(self.first_block_memory_effect_address_plus_one)
    }

    pub const fn is_straight_line_optimizable_candidate(&self) -> bool {
        self.is_straight_line_optimizable_candidate
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectGraphBuildReport {
    summary: EffectGraphAuditSummary,
    blocks: Vec<EffectGraphBlock>,
}

impl EffectGraphBuildReport {
    pub const fn new(
        summary: EffectGraphAuditSummary,
        blocks: Vec<EffectGraphBlock>,
    ) -> Self {
        Self { summary, blocks }
    }

    pub const fn summary(&self) -> &EffectGraphAuditSummary {
        &self.summary
    }

    pub fn into_summary(self) -> EffectGraphAuditSummary {
        self.summary
    }

    pub fn blocks(&self) -> &[EffectGraphBlock] {
        &self.blocks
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
