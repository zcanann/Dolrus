use crate::{
    EffectGraphDenseMemoryExecutorKind, EffectGraphExecutableEffectBlockHandle, EffectGraphExecutableEffectBlockRecord, EffectGraphMemoryEffectLayout,
};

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
