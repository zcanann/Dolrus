use super::exit_contracts::static_prepared_memory_effect_exit_contract;
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::{
    EffectGraphBlock, EffectGraphExecutableRegion, EffectGraphMemoryEffectPattern, EffectGraphPreparedMemoryEntryKind,
};
use emulation_gba_machine::{GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT, GbaMachineArm7tdmiPreparedBlockMemoryEntryImport};

pub(super) fn static_prepared_block_memory_entry_import_from_block(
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
    let dense_memory_instruction_count_from_entry = if static_prepared_memory_effect_entry_kind(block) == EffectGraphPreparedMemoryEntryKind::DenseMemory {
        static_prepared_dense_memory_instruction_count_from_block(block, instruction_count_from_entry)
    } else {
        None
    };
    let op_count = if is_block_memory_candidate {
        1
    } else if is_direct_memory_candidate {
        u16::try_from(direct_memory_instruction_count_from_entry?).ok()?
    } else if let Some(dense_memory_instruction_count_from_entry) = dense_memory_instruction_count_from_entry {
        u16::try_from(dense_memory_instruction_count_from_entry).ok()?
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

fn static_prepared_dense_memory_instruction_count_from_block(
    block: &EffectGraphBlock,
    instruction_count_from_entry: usize,
) -> Option<usize> {
    let memory_effect_instruction_count = block.memory_effect_instruction_count();
    if memory_effect_instruction_count == 0 || instruction_count_from_entry < memory_effect_instruction_count {
        return None;
    }
    if instruction_count_from_entry == memory_effect_instruction_count {
        return Some(memory_effect_instruction_count);
    }
    block
        .is_straight_line_optimizable_candidate()
        .then_some(memory_effect_instruction_count)
}

pub(super) const fn static_prepared_memory_effect_entry_kind(block: &EffectGraphBlock) -> EffectGraphPreparedMemoryEntryKind {
    match block.memory_effect_pattern() {
        EffectGraphMemoryEffectPattern::BlockMemoryCandidate => EffectGraphPreparedMemoryEntryKind::BlockMemory,
        EffectGraphMemoryEffectPattern::CopyCandidate | EffectGraphMemoryEffectPattern::FillCandidate | EffectGraphMemoryEffectPattern::TableInitCandidate => {
            EffectGraphPreparedMemoryEntryKind::DenseMemory
        }
        EffectGraphMemoryEffectPattern::GenericMemoryEffect => EffectGraphPreparedMemoryEntryKind::DirectMemory,
        EffectGraphMemoryEffectPattern::None => EffectGraphPreparedMemoryEntryKind::None,
    }
}
