#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EffectInstructionSet(u16);

impl EffectInstructionSet {
    pub const ARM7TDMI_ARM: Self = Self(1);
    pub const ARM7TDMI_THUMB: Self = Self(2);
    pub const POWERPC: Self = Self(3);

    pub const fn new(id: u16) -> Self {
        Self(id)
    }

    pub const fn id(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectGraphInstructionClass {
    RegisterOnly,
    MemoryRead,
    MemoryWrite,
    BlockMemory,
    Branch,
    Call,
    Return,
    System,
    Unknown,
}

impl EffectGraphInstructionClass {
    pub const fn is_memory_effect(self) -> bool {
        matches!(self, Self::MemoryRead | Self::MemoryWrite | Self::BlockMemory)
    }

    pub const fn is_optimizable_candidate(self) -> bool {
        matches!(
            self,
            Self::RegisterOnly | Self::MemoryRead | Self::MemoryWrite | Self::BlockMemory | Self::Branch | Self::Return
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectGraphMemoryEffectKind {
    None,
    Read,
    Write,
    BlockRead,
    BlockWrite,
    BlockReadWrite,
}

impl EffectGraphMemoryEffectKind {
    const READ_MASK: u8 = 1;
    const WRITE_MASK: u8 = 1 << 1;
    const BLOCK_MASK: u8 = 1 << 2;

    pub const fn from_instruction_class(class: EffectGraphInstructionClass) -> Self {
        match class {
            EffectGraphInstructionClass::MemoryRead => Self::Read,
            EffectGraphInstructionClass::MemoryWrite => Self::Write,
            EffectGraphInstructionClass::BlockMemory => Self::BlockReadWrite,
            _ => Self::None,
        }
    }

    pub const fn read_mask() -> u8 {
        Self::READ_MASK
    }

    pub const fn write_mask() -> u8 {
        Self::WRITE_MASK
    }

    pub const fn block_mask() -> u8 {
        Self::BLOCK_MASK
    }

    pub const fn effect_mask(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Read => Self::READ_MASK,
            Self::Write => Self::WRITE_MASK,
            Self::BlockRead => Self::READ_MASK | Self::BLOCK_MASK,
            Self::BlockWrite => Self::WRITE_MASK | Self::BLOCK_MASK,
            Self::BlockReadWrite => Self::READ_MASK | Self::WRITE_MASK | Self::BLOCK_MASK,
        }
    }

    pub const fn is_memory_effect(self) -> bool {
        self.effect_mask() != 0
    }

    pub const fn is_read_effect(self) -> bool {
        self.effect_mask() & Self::READ_MASK != 0
    }

    pub const fn is_write_effect(self) -> bool {
        self.effect_mask() & Self::WRITE_MASK != 0
    }

    pub const fn is_block_effect(self) -> bool {
        self.effect_mask() & Self::BLOCK_MASK != 0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphMemoryOperandShape {
    base_register_plus_one: u8,
    data_register_plus_one: u8,
    index_register_plus_one: u8,
    block_transfer_addressing_mask: u8,
    data_register_mask: u16,
    ordered_data_register_slots: u64,
    access_byte_width: u8,
    access_count: u8,
    immediate_offset: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphMemoryEffectPattern {
    #[default]
    None,
    GenericMemoryEffect,
    FillCandidate,
    TableInitCandidate,
    CopyCandidate,
    BlockMemoryCandidate,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphMemoryEffectLayout {
    memory_effect_mask: u8,
    source_base_register_plus_one: u8,
    destination_base_register_plus_one: u8,
    data_register_plus_one: u8,
    block_transfer_addressing_mask: u8,
    data_register_mask: u16,
    ordered_data_register_slots: u64,
    access_byte_width: u8,
    transfer_count: u32,
    source_start_offset: u32,
    destination_start_offset: u32,
}

impl EffectGraphMemoryEffectLayout {
    const BLOCK_TRANSFER_INCREMENT_ADDRESS_MASK: u8 = 1;
    const BLOCK_TRANSFER_PRE_INDEX_MASK: u8 = 1 << 1;
    const BLOCK_TRANSFER_WRITEBACK_MASK: u8 = 1 << 2;

    pub const fn none() -> Self {
        Self {
            memory_effect_mask: 0,
            source_base_register_plus_one: 0,
            destination_base_register_plus_one: 0,
            data_register_plus_one: 0,
            block_transfer_addressing_mask: 0,
            data_register_mask: 0,
            ordered_data_register_slots: 0,
            access_byte_width: 0,
            transfer_count: 0,
            source_start_offset: 0,
            destination_start_offset: 0,
        }
    }

    pub const fn fill(
        destination_base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        transfer_count: u32,
        destination_start_offset: u32,
    ) -> Self {
        Self {
            memory_effect_mask: EffectGraphMemoryEffectKind::Write.effect_mask(),
            source_base_register_plus_one: 0,
            destination_base_register_plus_one: destination_base_register_index.saturating_add(1),
            data_register_plus_one: data_register_index.saturating_add(1),
            block_transfer_addressing_mask: 0,
            data_register_mask: optional_register_mask(data_register_index.saturating_add(1)),
            ordered_data_register_slots: 0,
            access_byte_width,
            transfer_count,
            source_start_offset: 0,
            destination_start_offset,
        }
    }

    pub const fn table_init(
        destination_base_register_index: u8,
        data_register_mask: u16,
        ordered_data_register_slots: u64,
        access_byte_width: u8,
        transfer_count: u32,
        destination_start_offset: u32,
    ) -> Self {
        Self {
            memory_effect_mask: EffectGraphMemoryEffectKind::Write.effect_mask(),
            source_base_register_plus_one: 0,
            destination_base_register_plus_one: destination_base_register_index.saturating_add(1),
            data_register_plus_one: 0,
            block_transfer_addressing_mask: 0,
            data_register_mask,
            ordered_data_register_slots,
            access_byte_width,
            transfer_count,
            source_start_offset: 0,
            destination_start_offset,
        }
    }

    pub const fn copy(
        source_base_register_index: u8,
        destination_base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        transfer_count: u32,
        source_start_offset: u32,
        destination_start_offset: u32,
    ) -> Self {
        Self {
            memory_effect_mask: EffectGraphMemoryEffectKind::Read.effect_mask() | EffectGraphMemoryEffectKind::Write.effect_mask(),
            source_base_register_plus_one: source_base_register_index.saturating_add(1),
            destination_base_register_plus_one: destination_base_register_index.saturating_add(1),
            data_register_plus_one: data_register_index.saturating_add(1),
            block_transfer_addressing_mask: 0,
            data_register_mask: optional_register_mask(data_register_index.saturating_add(1)),
            ordered_data_register_slots: 0,
            access_byte_width,
            transfer_count,
            source_start_offset,
            destination_start_offset,
        }
    }

    pub const fn direct_read(
        source_base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        source_start_offset: u32,
    ) -> Self {
        Self {
            memory_effect_mask: EffectGraphMemoryEffectKind::Read.effect_mask(),
            source_base_register_plus_one: source_base_register_index.saturating_add(1),
            destination_base_register_plus_one: 0,
            data_register_plus_one: data_register_index.saturating_add(1),
            block_transfer_addressing_mask: 0,
            data_register_mask: optional_register_mask(data_register_index.saturating_add(1)),
            ordered_data_register_slots: 0,
            access_byte_width,
            transfer_count: 1,
            source_start_offset,
            destination_start_offset: 0,
        }
    }

    pub const fn direct_write(
        destination_base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        destination_start_offset: u32,
    ) -> Self {
        Self {
            memory_effect_mask: EffectGraphMemoryEffectKind::Write.effect_mask(),
            source_base_register_plus_one: 0,
            destination_base_register_plus_one: destination_base_register_index.saturating_add(1),
            data_register_plus_one: data_register_index.saturating_add(1),
            block_transfer_addressing_mask: 0,
            data_register_mask: optional_register_mask(data_register_index.saturating_add(1)),
            ordered_data_register_slots: 0,
            access_byte_width,
            transfer_count: 1,
            source_start_offset: 0,
            destination_start_offset,
        }
    }

    pub const fn block_memory(
        base_register_index: u8,
        data_register_mask: u16,
        ordered_data_register_slots: u64,
        access_byte_width: u8,
        transfer_count: u32,
    ) -> Self {
        Self::block_memory_with_kind(
            EffectGraphMemoryEffectKind::BlockReadWrite,
            base_register_index,
            data_register_mask,
            ordered_data_register_slots,
            access_byte_width,
            transfer_count,
        )
    }

    pub const fn block_memory_with_kind(
        memory_effect_kind: EffectGraphMemoryEffectKind,
        base_register_index: u8,
        data_register_mask: u16,
        ordered_data_register_slots: u64,
        access_byte_width: u8,
        transfer_count: u32,
    ) -> Self {
        Self::block_memory_with_kind_and_addressing(
            memory_effect_kind,
            base_register_index,
            data_register_mask,
            ordered_data_register_slots,
            access_byte_width,
            transfer_count,
            true,
            false,
            true,
        )
    }

    pub const fn block_memory_with_kind_and_addressing(
        memory_effect_kind: EffectGraphMemoryEffectKind,
        base_register_index: u8,
        data_register_mask: u16,
        ordered_data_register_slots: u64,
        access_byte_width: u8,
        transfer_count: u32,
        increment_address: bool,
        pre_index: bool,
        writeback: bool,
    ) -> Self {
        Self {
            memory_effect_mask: memory_effect_kind.effect_mask(),
            source_base_register_plus_one: base_register_index.saturating_add(1),
            destination_base_register_plus_one: base_register_index.saturating_add(1),
            data_register_plus_one: 0,
            block_transfer_addressing_mask: block_transfer_addressing_mask(increment_address, pre_index, writeback),
            data_register_mask,
            ordered_data_register_slots,
            access_byte_width,
            transfer_count,
            source_start_offset: 0,
            destination_start_offset: 0,
        }
    }

    pub const fn memory_effect_mask(self) -> u8 {
        self.memory_effect_mask
    }

    pub const fn is_read_effect(self) -> bool {
        self.memory_effect_mask & EffectGraphMemoryEffectKind::read_mask() != 0
    }

    pub const fn is_write_effect(self) -> bool {
        self.memory_effect_mask & EffectGraphMemoryEffectKind::write_mask() != 0
    }

    pub const fn is_block_effect(self) -> bool {
        self.memory_effect_mask & EffectGraphMemoryEffectKind::block_mask() != 0
    }

    pub const fn block_transfer_increments_address(self) -> bool {
        self.block_transfer_addressing_mask & Self::BLOCK_TRANSFER_INCREMENT_ADDRESS_MASK != 0
    }

    pub const fn block_transfer_pre_indexes(self) -> bool {
        self.block_transfer_addressing_mask & Self::BLOCK_TRANSFER_PRE_INDEX_MASK != 0
    }

    pub const fn block_transfer_writes_back(self) -> bool {
        self.block_transfer_addressing_mask & Self::BLOCK_TRANSFER_WRITEBACK_MASK != 0
    }

    pub const fn source_base_register_index(self) -> Option<u8> {
        unpack_optional_u8(self.source_base_register_plus_one)
    }

    pub const fn destination_base_register_index(self) -> Option<u8> {
        unpack_optional_u8(self.destination_base_register_plus_one)
    }

    pub const fn data_register_index(self) -> Option<u8> {
        unpack_optional_u8(self.data_register_plus_one)
    }

    pub const fn data_register_mask(self) -> u16 {
        self.data_register_mask
    }

    pub const fn ordered_data_register_slots(self) -> u64 {
        self.ordered_data_register_slots
    }

    pub const fn ordered_data_register_index(
        self,
        transfer_index: u32,
    ) -> Option<u8> {
        if transfer_index >= self.transfer_count || transfer_index >= 16 {
            None
        } else {
            Some(((self.ordered_data_register_slots >> (transfer_index * 4)) & 0xF) as u8)
        }
    }

    pub const fn access_byte_width(self) -> u8 {
        self.access_byte_width
    }

    pub const fn transfer_count(self) -> u32 {
        self.transfer_count
    }

    pub const fn source_start_offset(self) -> u32 {
        self.source_start_offset
    }

    pub const fn destination_start_offset(self) -> u32 {
        self.destination_start_offset
    }

    pub const fn transfer_byte_count(self) -> u64 {
        (self.transfer_count as u64).saturating_mul(self.access_byte_width as u64)
    }

    pub const fn is_known(self) -> bool {
        self.access_byte_width != 0 && self.transfer_count != 0
    }
}

impl EffectGraphMemoryOperandShape {
    const BLOCK_TRANSFER_INCREMENT_ADDRESS_MASK: u8 = EffectGraphMemoryEffectLayout::BLOCK_TRANSFER_INCREMENT_ADDRESS_MASK;
    const BLOCK_TRANSFER_PRE_INDEX_MASK: u8 = EffectGraphMemoryEffectLayout::BLOCK_TRANSFER_PRE_INDEX_MASK;
    const BLOCK_TRANSFER_WRITEBACK_MASK: u8 = EffectGraphMemoryEffectLayout::BLOCK_TRANSFER_WRITEBACK_MASK;

    pub const fn none() -> Self {
        Self {
            base_register_plus_one: 0,
            data_register_plus_one: 0,
            index_register_plus_one: 0,
            block_transfer_addressing_mask: 0,
            data_register_mask: 0,
            ordered_data_register_slots: 0,
            access_byte_width: 0,
            access_count: 0,
            immediate_offset: 0,
        }
    }

    pub const fn with_immediate_offset(
        base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        immediate_offset: u32,
    ) -> Self {
        Self {
            base_register_plus_one: base_register_index.saturating_add(1),
            data_register_plus_one: data_register_index.saturating_add(1),
            index_register_plus_one: 0,
            block_transfer_addressing_mask: 0,
            data_register_mask: optional_register_mask(data_register_index.saturating_add(1)),
            ordered_data_register_slots: 0,
            access_byte_width,
            access_count: 1,
            immediate_offset,
        }
    }

    pub const fn register_offset(
        base_register_index: u8,
        data_register_index: u8,
        index_register_index: u8,
        access_byte_width: u8,
    ) -> Self {
        Self {
            base_register_plus_one: base_register_index.saturating_add(1),
            data_register_plus_one: data_register_index.saturating_add(1),
            index_register_plus_one: index_register_index.saturating_add(1),
            block_transfer_addressing_mask: 0,
            data_register_mask: optional_register_mask(data_register_index.saturating_add(1)),
            ordered_data_register_slots: 0,
            access_byte_width,
            access_count: 1,
            immediate_offset: 0,
        }
    }

    pub const fn sequential_block(
        base_register_index: u8,
        access_byte_width: u8,
        access_count: u8,
    ) -> Self {
        Self {
            base_register_plus_one: base_register_index.saturating_add(1),
            data_register_plus_one: 0,
            index_register_plus_one: 0,
            block_transfer_addressing_mask: 0,
            data_register_mask: 0,
            ordered_data_register_slots: 0,
            access_byte_width,
            access_count,
            immediate_offset: 0,
        }
    }

    pub fn sequential_register_block(
        base_register_index: u8,
        access_byte_width: u8,
        register_list: u16,
    ) -> Self {
        Self::sequential_register_block_with_addressing(base_register_index, access_byte_width, register_list, true, false, true)
    }

    pub fn sequential_register_block_with_addressing(
        base_register_index: u8,
        access_byte_width: u8,
        register_list: u16,
        increment_address: bool,
        pre_index: bool,
        writeback: bool,
    ) -> Self {
        let access_count = register_list.count_ones().max(1).min(u32::from(u8::MAX)) as u8;
        let mut ordered_data_register_slots = 0u64;
        let mut slot_index = 0u32;
        if register_list == 0 {
            ordered_data_register_slots = 15;
        } else {
            for register_index in 0..16 {
                if register_list & (1u16 << register_index) == 0 {
                    continue;
                }
                ordered_data_register_slots |= (register_index as u64) << (slot_index * 4);
                slot_index += 1;
            }
        }
        Self {
            base_register_plus_one: base_register_index.saturating_add(1),
            data_register_plus_one: 0,
            index_register_plus_one: 0,
            block_transfer_addressing_mask: block_transfer_addressing_mask(increment_address, pre_index, writeback),
            data_register_mask: register_list,
            ordered_data_register_slots,
            access_byte_width,
            access_count,
            immediate_offset: 0,
        }
    }

    pub const fn base_register_index(self) -> Option<u8> {
        unpack_optional_u8(self.base_register_plus_one)
    }

    pub const fn data_register_index(self) -> Option<u8> {
        unpack_optional_u8(self.data_register_plus_one)
    }

    pub const fn index_register_index(self) -> Option<u8> {
        unpack_optional_u8(self.index_register_plus_one)
    }

    pub const fn access_byte_width(self) -> u8 {
        self.access_byte_width
    }

    pub const fn access_count(self) -> u8 {
        self.access_count
    }

    pub const fn data_register_mask(self) -> u16 {
        self.data_register_mask
    }

    pub const fn ordered_data_register_slots(self) -> u64 {
        self.ordered_data_register_slots
    }

    pub const fn ordered_data_register_index(
        self,
        transfer_index: u32,
    ) -> Option<u8> {
        if transfer_index >= self.access_count as u32 || transfer_index >= 16 {
            None
        } else {
            Some(((self.ordered_data_register_slots >> (transfer_index * 4)) & 0xF) as u8)
        }
    }

    pub const fn immediate_offset(self) -> u32 {
        self.immediate_offset
    }

    pub const fn block_transfer_increments_address(self) -> bool {
        self.block_transfer_addressing_mask & Self::BLOCK_TRANSFER_INCREMENT_ADDRESS_MASK != 0
    }

    pub const fn block_transfer_pre_indexes(self) -> bool {
        self.block_transfer_addressing_mask & Self::BLOCK_TRANSFER_PRE_INDEX_MASK != 0
    }

    pub const fn block_transfer_writes_back(self) -> bool {
        self.block_transfer_addressing_mask & Self::BLOCK_TRANSFER_WRITEBACK_MASK != 0
    }

    pub const fn is_known(self) -> bool {
        self.base_register_plus_one != 0 && self.access_byte_width != 0 && self.access_count != 0
    }

    pub const fn register_mask(self) -> u16 {
        optional_register_mask(self.base_register_plus_one)
            | optional_register_mask(self.data_register_plus_one)
            | optional_register_mask(self.index_register_plus_one)
            | self.data_register_mask
    }
}

const fn block_transfer_addressing_mask(
    increment_address: bool,
    pre_index: bool,
    writeback: bool,
) -> u8 {
    (if increment_address {
        EffectGraphMemoryEffectLayout::BLOCK_TRANSFER_INCREMENT_ADDRESS_MASK
    } else {
        0
    }) | (if pre_index {
        EffectGraphMemoryEffectLayout::BLOCK_TRANSFER_PRE_INDEX_MASK
    } else {
        0
    }) | (if writeback {
        EffectGraphMemoryEffectLayout::BLOCK_TRANSFER_WRITEBACK_MASK
    } else {
        0
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectGraphEdgeKind {
    Fallthrough,
    Branch,
    ConditionalBranch,
    Call,
    Return,
    IndirectBranch,
    Trap,
    Unknown,
}

impl EffectGraphEdgeKind {
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Branch | Self::Return | Self::IndirectBranch | Self::Trap | Self::Unknown)
    }

    pub const fn is_call_like(self) -> bool {
        matches!(self, Self::Call)
    }

    pub const fn is_indirect_or_unknown(self) -> bool {
        matches!(self, Self::IndirectBranch | Self::Unknown)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectGraphEdge {
    kind: EffectGraphEdgeKind,
    target_address_plus_one: u64,
}

impl EffectGraphEdge {
    pub const fn new(
        kind: EffectGraphEdgeKind,
        target_address: Option<u64>,
    ) -> Self {
        Self {
            kind,
            target_address_plus_one: match target_address {
                Some(target_address) => target_address.wrapping_add(1),
                None => 0,
            },
        }
    }

    pub const fn fallthrough(target_address: u64) -> Self {
        Self::new(EffectGraphEdgeKind::Fallthrough, Some(target_address))
    }

    pub const fn branch(target_address: u64) -> Self {
        Self::new(EffectGraphEdgeKind::Branch, Some(target_address))
    }

    pub const fn conditional_branch(target_address: u64) -> Self {
        Self::new(EffectGraphEdgeKind::ConditionalBranch, Some(target_address))
    }

    pub const fn call(target_address: Option<u64>) -> Self {
        Self::new(EffectGraphEdgeKind::Call, target_address)
    }

    pub const fn indirect_branch() -> Self {
        Self::new(EffectGraphEdgeKind::IndirectBranch, None)
    }

    pub const fn return_edge() -> Self {
        Self::new(EffectGraphEdgeKind::Return, None)
    }

    pub const fn trap() -> Self {
        Self::new(EffectGraphEdgeKind::Trap, None)
    }

    pub const fn unknown() -> Self {
        Self::new(EffectGraphEdgeKind::Unknown, None)
    }

    pub const fn kind(self) -> EffectGraphEdgeKind {
        self.kind
    }

    pub const fn target_address(self) -> Option<u64> {
        if self.target_address_plus_one == 0 {
            None
        } else {
            Some(self.target_address_plus_one.wrapping_sub(1))
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectGraphInstructionEdges {
    edges: [EffectGraphEdge; 2],
    len: u8,
}

impl EffectGraphInstructionEdges {
    pub const fn empty() -> Self {
        Self {
            edges: [EffectGraphEdge::unknown(); 2],
            len: 0,
        }
    }

    pub const fn one(edge: EffectGraphEdge) -> Self {
        Self {
            edges: [edge, EffectGraphEdge::unknown()],
            len: 1,
        }
    }

    pub const fn two(
        first_edge: EffectGraphEdge,
        second_edge: EffectGraphEdge,
    ) -> Self {
        Self {
            edges: [first_edge, second_edge],
            len: 2,
        }
    }

    pub fn extend_from_slice(
        &mut self,
        edges: &[EffectGraphEdge],
    ) {
        for edge in edges {
            if usize::from(self.len) >= self.edges.len() {
                return;
            }
            self.edges[usize::from(self.len)] = *edge;
            self.len = self.len.saturating_add(1);
        }
    }

    pub fn as_slice(&self) -> &[EffectGraphEdge] {
        &self.edges[..usize::from(self.len)]
    }
}

impl Default for EffectGraphInstructionEdges {
    fn default() -> Self {
        Self::empty()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectGraphInstructionFacts {
    address: u64,
    byte_len: u8,
    instruction_set: EffectInstructionSet,
    class: EffectGraphInstructionClass,
    memory_effect_kind: EffectGraphMemoryEffectKind,
    memory_operand_shape: EffectGraphMemoryOperandShape,
    fallthrough_address_plus_one: u64,
    edges: EffectGraphInstructionEdges,
}

impl Default for EffectGraphInstructionFacts {
    fn default() -> Self {
        Self::new_with_memory_effect_operand_and_edges(
            0,
            0,
            EffectInstructionSet::default(),
            EffectGraphInstructionClass::Unknown,
            EffectGraphMemoryEffectKind::None,
            EffectGraphMemoryOperandShape::none(),
            None,
            EffectGraphInstructionEdges::empty(),
        )
    }
}

impl EffectGraphInstructionFacts {
    pub const fn new_with_edges(
        address: u64,
        byte_len: u8,
        instruction_set: EffectInstructionSet,
        class: EffectGraphInstructionClass,
        fallthrough_address: Option<u64>,
        edges: EffectGraphInstructionEdges,
    ) -> Self {
        Self::new_with_memory_effect_operand_and_edges(
            address,
            byte_len,
            instruction_set,
            class,
            EffectGraphMemoryEffectKind::from_instruction_class(class),
            EffectGraphMemoryOperandShape::none(),
            fallthrough_address,
            edges,
        )
    }

    pub const fn new_with_memory_effect_and_edges(
        address: u64,
        byte_len: u8,
        instruction_set: EffectInstructionSet,
        class: EffectGraphInstructionClass,
        memory_effect_kind: EffectGraphMemoryEffectKind,
        fallthrough_address: Option<u64>,
        edges: EffectGraphInstructionEdges,
    ) -> Self {
        Self::new_with_memory_effect_operand_and_edges(
            address,
            byte_len,
            instruction_set,
            class,
            memory_effect_kind,
            EffectGraphMemoryOperandShape::none(),
            fallthrough_address,
            edges,
        )
    }

    pub const fn new_with_memory_effect_operand_and_edges(
        address: u64,
        byte_len: u8,
        instruction_set: EffectInstructionSet,
        class: EffectGraphInstructionClass,
        memory_effect_kind: EffectGraphMemoryEffectKind,
        memory_operand_shape: EffectGraphMemoryOperandShape,
        fallthrough_address: Option<u64>,
        edges: EffectGraphInstructionEdges,
    ) -> Self {
        Self {
            address,
            byte_len,
            instruction_set,
            class,
            memory_effect_kind,
            memory_operand_shape,
            fallthrough_address_plus_one: pack_optional_address(fallthrough_address),
            edges,
        }
    }

    pub const fn address(&self) -> u64 {
        self.address
    }

    pub const fn byte_len(&self) -> u8 {
        self.byte_len
    }

    pub const fn end_address(&self) -> u64 {
        self.address.saturating_add(self.byte_len as u64)
    }

    pub const fn instruction_set(&self) -> EffectInstructionSet {
        self.instruction_set
    }

    pub const fn class(&self) -> EffectGraphInstructionClass {
        self.class
    }

    pub const fn memory_effect_kind(&self) -> EffectGraphMemoryEffectKind {
        self.memory_effect_kind
    }

    pub const fn memory_operand_shape(&self) -> EffectGraphMemoryOperandShape {
        self.memory_operand_shape
    }

    pub const fn fallthrough_address(&self) -> Option<u64> {
        unpack_optional_address(self.fallthrough_address_plus_one)
    }

    pub fn edges(&self) -> &[EffectGraphEdge] {
        self.edges.as_slice()
    }

    pub fn has_terminal_edge(&self) -> bool {
        self.edges().iter().any(|edge| edge.kind().is_terminal())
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

const fn unpack_optional_u8(value_plus_one: u8) -> Option<u8> {
    if value_plus_one == 0 { None } else { Some(value_plus_one - 1) }
}

const fn optional_register_mask(register_plus_one: u8) -> u16 {
    if register_plus_one == 0 || register_plus_one > 16 {
        0
    } else {
        1u16 << (register_plus_one - 1)
    }
}
