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
