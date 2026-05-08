use crate::{
    EffectGraphExecutableEffectBlockHandle, EffectGraphExecutableEffectBlockRecord, EffectGraphMemoryEffectLayout, EffectGraphMemoryEffectPattern,
    EffectGraphSummaryBundle,
};
use common_types::{Arena, ArenaHandle};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphDenseMemoryExecutorKind {
    #[default]
    Noop,
    Fill,
    TableInit,
    Copy,
    BlockMemory,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphDenseMemoryExecutorContract {
    kind: EffectGraphDenseMemoryExecutorKind,
    effect_block_handle_plus_one: u32,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    required_register_invariant_mask: u16,
    entry_address: u64,
    end_address_exclusive: u64,
    instruction_count: u32,
}

impl EffectGraphDenseMemoryExecutorContract {
    pub fn from_effect_block(
        effect_block_handle: EffectGraphExecutableEffectBlockHandle,
        effect_block: EffectGraphExecutableEffectBlockRecord,
    ) -> Option<Self> {
        let kind = EffectGraphDenseMemoryExecutorKind::from_memory_effect_pattern(effect_block.memory_effect_pattern())?;
        if !effect_block.memory_payload_is_dense() {
            return None;
        }
        let memory_effect_layout = effect_block.memory_effect_layout();
        if !memory_effect_layout.is_known() {
            return None;
        }

        let effect_block_handle_plus_one = u32::try_from(effect_block_handle.as_usize())
            .ok()?
            .checked_add(1)?;
        Some(Self {
            kind,
            effect_block_handle_plus_one,
            memory_effect_layout,
            required_register_invariant_mask: effect_block.required_register_invariant_mask(),
            entry_address: effect_block.entry_address(),
            end_address_exclusive: effect_block.end_address_exclusive(),
            instruction_count: effect_block.instruction_count(),
        })
    }

    pub const fn kind(self) -> EffectGraphDenseMemoryExecutorKind {
        self.kind
    }

    pub const fn is_noop(self) -> bool {
        matches!(self.kind, EffectGraphDenseMemoryExecutorKind::Noop)
    }

    pub const fn effect_block_handle(self) -> Option<EffectGraphExecutableEffectBlockHandle> {
        if self.effect_block_handle_plus_one == 0 {
            None
        } else {
            Some(EffectGraphExecutableEffectBlockHandle::new(self.effect_block_handle_plus_one - 1))
        }
    }

    pub const fn required_register_invariant_mask(self) -> u16 {
        self.required_register_invariant_mask
    }

    pub const fn memory_effect_layout(self) -> EffectGraphMemoryEffectLayout {
        self.memory_effect_layout
    }

    pub const fn source_base_register_index(self) -> Option<u8> {
        self.memory_effect_layout.source_base_register_index()
    }

    pub const fn destination_base_register_index(self) -> Option<u8> {
        self.memory_effect_layout.destination_base_register_index()
    }

    pub const fn data_register_index(self) -> Option<u8> {
        self.memory_effect_layout.data_register_index()
    }

    pub const fn data_register_mask(self) -> u16 {
        self.memory_effect_layout.data_register_mask()
    }

    pub const fn ordered_data_register_slots(self) -> u64 {
        self.memory_effect_layout.ordered_data_register_slots()
    }

    pub const fn ordered_data_register_index(
        self,
        transfer_index: u32,
    ) -> Option<u8> {
        self.memory_effect_layout
            .ordered_data_register_index(transfer_index)
    }

    pub const fn access_byte_width(self) -> u8 {
        self.memory_effect_layout.access_byte_width()
    }

    pub const fn transfer_count(self) -> u32 {
        self.memory_effect_layout.transfer_count()
    }

    pub const fn transfer_byte_count(self) -> u64 {
        self.memory_effect_layout.transfer_byte_count()
    }

    pub const fn source_start_offset(self) -> u32 {
        self.memory_effect_layout.source_start_offset()
    }

    pub const fn destination_start_offset(self) -> u32 {
        self.memory_effect_layout.destination_start_offset()
    }

    pub const fn block_transfer_increments_address(self) -> bool {
        self.memory_effect_layout.block_transfer_increments_address()
    }

    pub const fn block_transfer_pre_indexes(self) -> bool {
        self.memory_effect_layout.block_transfer_pre_indexes()
    }

    pub const fn block_transfer_writes_back(self) -> bool {
        self.memory_effect_layout.block_transfer_writes_back()
    }

    pub const fn entry_address(self) -> u64 {
        self.entry_address
    }

    pub const fn end_address_exclusive(self) -> u64 {
        self.end_address_exclusive
    }

    pub const fn instruction_count(self) -> u32 {
        self.instruction_count
    }
}

impl EffectGraphDenseMemoryExecutorKind {
    const fn from_memory_effect_pattern(memory_effect_pattern: EffectGraphMemoryEffectPattern) -> Option<Self> {
        match memory_effect_pattern {
            EffectGraphMemoryEffectPattern::FillCandidate => Some(Self::Fill),
            EffectGraphMemoryEffectPattern::TableInitCandidate => Some(Self::TableInit),
            EffectGraphMemoryEffectPattern::CopyCandidate => Some(Self::Copy),
            EffectGraphMemoryEffectPattern::BlockMemoryCandidate => Some(Self::BlockMemory),
            EffectGraphMemoryEffectPattern::None | EffectGraphMemoryEffectPattern::GenericMemoryEffect => None,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphDenseMemoryExecutorContracts {
    contracts: Arena<EffectGraphDenseMemoryExecutorContract>,
    contract_handles_by_effect_block_index: Vec<ArenaHandle>,
}

impl EffectGraphDenseMemoryExecutorContracts {
    pub fn from_bundle(bundle: &EffectGraphSummaryBundle) -> Self {
        let mut contracts = Arena::new();
        contracts.ensure_min_capacity(bundle.executable_effect_blocks().len().saturating_add(1));
        let mut contract_handles_by_effect_block_index = Vec::with_capacity(bundle.executable_effect_blocks().len());

        for (effect_block_index, effect_block) in bundle.executable_effect_blocks().iter().copied().enumerate() {
            let contract_handle = u32::try_from(effect_block_index)
                .ok()
                .map(EffectGraphExecutableEffectBlockHandle::new)
                .and_then(|effect_block_handle| EffectGraphDenseMemoryExecutorContract::from_effect_block(effect_block_handle, effect_block))
                .map(|contract| contracts.insert(contract))
                .unwrap_or_default();
            contract_handles_by_effect_block_index.push(contract_handle);
        }

        Self {
            contracts,
            contract_handles_by_effect_block_index,
        }
    }

    pub fn contract(
        &self,
        handle: ArenaHandle,
    ) -> &EffectGraphDenseMemoryExecutorContract {
        self.contracts.get(handle)
    }

    pub fn contract_handle_for_effect_block(
        &self,
        effect_block_handle: EffectGraphExecutableEffectBlockHandle,
    ) -> ArenaHandle {
        self.contract_handles_by_effect_block_index
            .get(effect_block_handle.as_usize())
            .copied()
            .unwrap_or_default()
    }

    pub fn contract_count(&self) -> usize {
        self.contract_handles_by_effect_block_index
            .iter()
            .filter(|handle| !handle.is_dummy())
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::{EffectGraphDenseMemoryExecutorContracts, EffectGraphDenseMemoryExecutorKind};
    use crate::{
        EffectGraphEdge, EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphInstructionClass, EffectGraphInstructionEdges,
        EffectGraphInstructionFacts, EffectGraphMemoryEffectKind, EffectGraphMemoryOperandShape, EffectGraphNormalizedRegion, EffectInstructionSet,
        build_effect_graph_audit, build_effect_graph_summary_bundle_from_blocks,
    };
    use common_types::ArenaHandle;

    #[test]
    fn zero_handle_returns_noop_executor_contract() {
        let contracts = EffectGraphDenseMemoryExecutorContracts::default();

        assert!(contracts.contract(ArenaHandle::default()).is_noop());
        assert_eq!(contracts.contract(ArenaHandle::default()).kind(), EffectGraphDenseMemoryExecutorKind::Noop);
    }

    #[test]
    fn dense_fill_effect_block_gets_executor_contract() {
        let bundle = bundle_from_instructions(vec![
            memory_write(0x0800_0000, Some(0x0800_0002), 1, 2, 4, 0),
            memory_write(0x0800_0002, None, 1, 2, 4, 4),
        ]);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("fill candidate effect block");
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);
        let contract_handle = contracts.contract_handle_for_effect_block(effect_block_handle);
        let contract = *contracts.contract(contract_handle);

        assert_eq!(contracts.contract_count(), 1);
        assert_eq!(contract.kind(), EffectGraphDenseMemoryExecutorKind::Fill);
        assert_eq!(contract.effect_block_handle(), Some(effect_block_handle));
        assert_eq!(contract.required_register_invariant_mask(), (1u16 << 1) | (1u16 << 2));
        assert_eq!(contract.source_base_register_index(), None);
        assert_eq!(contract.destination_base_register_index(), Some(1));
        assert_eq!(contract.data_register_index(), Some(2));
        assert_eq!(contract.data_register_mask(), 1u16 << 2);
        assert_eq!(contract.access_byte_width(), 4);
        assert_eq!(contract.transfer_count(), 2);
        assert_eq!(contract.transfer_byte_count(), 8);
        assert_eq!(contract.destination_start_offset(), 0);
        assert_eq!(contract.entry_address(), 0x0800_0000);
        assert_eq!(contract.end_address_exclusive(), 0x0800_0004);
        assert_eq!(contract.instruction_count(), 2);
    }

    #[test]
    fn dense_copy_effect_block_gets_executor_contract() {
        let bundle = bundle_from_instructions(vec![
            memory_read(0x0800_0000, Some(0x0800_0002), 1, 3, 4, 0),
            memory_write(0x0800_0002, Some(0x0800_0004), 2, 3, 4, 0),
            memory_read(0x0800_0004, Some(0x0800_0006), 1, 3, 4, 4),
            memory_write(0x0800_0006, None, 2, 3, 4, 4),
        ]);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("copy candidate effect block");
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);

        let contract = *contracts.contract(contracts.contract_handle_for_effect_block(effect_block_handle));

        assert_eq!(contract.kind(), EffectGraphDenseMemoryExecutorKind::Copy);
        assert_eq!(contract.source_base_register_index(), Some(1));
        assert_eq!(contract.destination_base_register_index(), Some(2));
        assert_eq!(contract.data_register_index(), Some(3));
        assert_eq!(contract.access_byte_width(), 4);
        assert_eq!(contract.transfer_count(), 2);
        assert_eq!(contract.source_start_offset(), 0);
        assert_eq!(contract.destination_start_offset(), 0);
    }

    #[test]
    fn dense_table_init_effect_block_keeps_ordered_data_register_slots() {
        let bundle = bundle_from_instructions(vec![
            memory_write(0x0800_0000, Some(0x0800_0002), 1, 2, 4, 0),
            memory_write(0x0800_0002, Some(0x0800_0004), 1, 4, 4, 4),
            memory_write(0x0800_0004, None, 1, 3, 4, 8),
        ]);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("table-init candidate effect block");
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);

        let contract = *contracts.contract(contracts.contract_handle_for_effect_block(effect_block_handle));

        assert_eq!(contract.kind(), EffectGraphDenseMemoryExecutorKind::TableInit);
        assert_eq!(contract.destination_base_register_index(), Some(1));
        assert_eq!(contract.data_register_mask(), (1u16 << 2) | (1u16 << 3) | (1u16 << 4));
        assert_eq!(contract.ordered_data_register_index(0), Some(2));
        assert_eq!(contract.ordered_data_register_index(1), Some(4));
        assert_eq!(contract.ordered_data_register_index(2), Some(3));
        assert_eq!(contract.ordered_data_register_index(3), None);
        assert_eq!(contract.access_byte_width(), 4);
        assert_eq!(contract.transfer_count(), 3);
        assert_eq!(contract.destination_start_offset(), 0);
    }

    #[test]
    fn dense_block_memory_effect_block_keeps_ordered_data_register_slots() {
        let bundle = bundle_from_instructions(vec![
            block_memory(0x0800_0000, Some(0x0800_0002), 7, 0b0000_0000_1010_0101),
            block_memory(0x0800_0002, None, 7, 0b0000_0000_1010_0101),
        ]);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("block-memory candidate effect block");
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);

        let contract = *contracts.contract(contracts.contract_handle_for_effect_block(effect_block_handle));

        assert_eq!(contract.kind(), EffectGraphDenseMemoryExecutorKind::BlockMemory);
        assert_eq!(contract.source_base_register_index(), Some(7));
        assert_eq!(contract.destination_base_register_index(), Some(7));
        assert_eq!(contract.data_register_mask(), (1u16 << 0) | (1u16 << 2) | (1u16 << 5) | (1u16 << 7));
        assert_eq!(contract.ordered_data_register_index(0), Some(0));
        assert_eq!(contract.ordered_data_register_index(1), Some(2));
        assert_eq!(contract.ordered_data_register_index(2), Some(5));
        assert_eq!(contract.ordered_data_register_index(3), Some(7));
        assert_eq!(contract.ordered_data_register_index(4), None);
        assert_eq!(contract.access_byte_width(), 4);
        assert_eq!(contract.transfer_count(), 4);
        assert!(contract.block_transfer_increments_address());
        assert!(!contract.block_transfer_pre_indexes());
        assert!(contract.block_transfer_writes_back());
    }

    #[test]
    fn mixed_fill_effect_block_gets_noop_executor_contract() {
        let bundle = bundle_from_instructions(vec![
            memory_write(0x0800_0000, Some(0x0800_0002), 1, 2, 4, 0),
            memory_write(0x0800_0002, Some(0x0800_0004), 1, 2, 4, 4),
            register_only_return(0x0800_0004),
        ]);
        let effect_block_handle = bundle.executable_spans()[0]
            .executable_effect_block_handle()
            .expect("mixed fill candidate effect block");
        let contracts = EffectGraphDenseMemoryExecutorContracts::from_bundle(&bundle);

        assert_eq!(contracts.contract_count(), 0);
        assert!(
            contracts
                .contract(contracts.contract_handle_for_effect_block(effect_block_handle))
                .is_noop()
        );
    }

    fn bundle_from_instructions(instructions: Vec<EffectGraphInstructionFacts>) -> crate::EffectGraphSummaryBundle {
        let bytes = [0u8; 16];
        let snapshot = crate::EffectGraphExecutionSnapshot::new(vec![EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(0x0800_0000, bytes.len() as u64),
            &bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        )]);
        let build_report = build_effect_graph_audit(instructions);

        build_effect_graph_summary_bundle_from_blocks(&snapshot, &build_report, EffectInstructionSet::ARM7TDMI_THUMB, 1)
    }

    fn memory_read(
        address: u64,
        fallthrough_address: Option<u64>,
        base_register_index: u8,
        data_register_index: u8,
        access_byte_width: u8,
        immediate_offset: u32,
    ) -> EffectGraphInstructionFacts {
        memory_access(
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
        memory_access(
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

    fn memory_access(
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
        base_register_index: u8,
        register_list: u16,
    ) -> EffectGraphInstructionFacts {
        EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
            address,
            2,
            EffectInstructionSet::ARM7TDMI_THUMB,
            EffectGraphInstructionClass::BlockMemory,
            EffectGraphMemoryEffectKind::BlockWrite,
            EffectGraphMemoryOperandShape::sequential_register_block(base_register_index, 4, register_list),
            fallthrough_address,
            EffectGraphInstructionEdges::empty(),
        )
    }

    fn register_only_return(address: u64) -> EffectGraphInstructionFacts {
        EffectGraphInstructionFacts::new_with_edges(
            address,
            2,
            EffectInstructionSet::ARM7TDMI_THUMB,
            EffectGraphInstructionClass::Return,
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge()),
        )
    }
}
