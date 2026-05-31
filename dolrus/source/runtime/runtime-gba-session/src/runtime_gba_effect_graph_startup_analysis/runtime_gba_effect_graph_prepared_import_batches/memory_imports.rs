use super::exit_contracts::{static_prepared_entry_fallthrough_program_counter, static_prepared_memory_effect_exit_contract};
use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_arm7tdmi_instruction_classification::{
    arm_opcode_bits_at_address, classify_arm_instruction, classify_thumb_instruction, thumb_opcode_bits_at_address,
};
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::{
    EffectGraphBlock, EffectGraphExecutableRegion, EffectGraphMemoryEffectLayout, EffectGraphMemoryEffectPattern, EffectGraphPreparedExitContract,
    EffectGraphPreparedMemoryEntryKind,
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
    let instruction_count_from_entry =
        static_prepared_memory_effect_instruction_count_from_entry(rom_region, block, instruction_address, execution_mode, instruction_width)?;
    let is_block_memory_candidate = block.memory_effect_pattern() == EffectGraphMemoryEffectPattern::BlockMemoryCandidate;
    if is_block_memory_candidate && !arm_block_memory_candidate_has_importable_condition(rom_region, block, execution_mode) {
        return None;
    }
    if is_block_memory_candidate && block.memory_effect_instruction_count() != 1 {
        return None;
    }
    if is_block_memory_candidate && execution_mode == ArmExecutionMode::Thumb {
        return None;
    }
    let is_dense_memory_candidate = matches!(
        block.memory_effect_pattern(),
        EffectGraphMemoryEffectPattern::CopyCandidate | EffectGraphMemoryEffectPattern::FillCandidate | EffectGraphMemoryEffectPattern::TableInitCandidate
    );
    if is_dense_memory_candidate && dense_memory_candidate_has_back_edge_to_memory_body(block) {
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

pub(super) fn static_prepared_direct_memory_entry_import_with_adjacent_register_suffix(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    next_block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    let entry_import = static_prepared_block_memory_entry_import_from_block(rom_region, block, execution_mode)?;
    if entry_import.kind() != EffectGraphPreparedMemoryEntryKind::DirectMemory
        || !entry_import.exit_contract().is_static_fallthrough()
        || entry_import.exit_contract().fallthrough_program_counter()
            != static_prepared_entry_fallthrough_program_counter(entry_import.instruction_address(), execution_mode, entry_import.op_count())
        || !block.outgoing_edges().is_empty()
        || next_block.has_memory_effect()
        || !next_block.is_straight_line_optimizable_candidate()
        || block.end_address_exclusive() != next_block.start_address()
    {
        return None;
    }

    let suffix_instruction_count = if next_block.outgoing_edges().is_empty() {
        next_block.instruction_count()
    } else {
        next_block.instruction_count().checked_sub(1)?
    };
    let suffix_op_count = u16::try_from(suffix_instruction_count).ok()?;
    let op_count = entry_import.op_count().saturating_add(suffix_op_count);
    if suffix_op_count == 0 || op_count <= entry_import.op_count() || usize::from(op_count) > GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT {
        return None;
    }
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    let exit_contract = if next_block.outgoing_edges().is_empty() {
        EffectGraphPreparedExitContract::static_fallthrough(static_prepared_entry_fallthrough_program_counter(
            entry_import.instruction_address(),
            execution_mode,
            op_count,
        ))
    } else {
        let exit_contract = static_prepared_memory_effect_exit_contract(
            rom_region,
            next_block,
            entry_import.instruction_address(),
            execution_mode,
            op_count,
            instruction_width,
        );
        if !exit_contract.has_dynamic_exit() {
            return None;
        }
        exit_contract
    };
    Some(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
        entry_import.instruction_address(),
        execution_mode,
        EffectGraphPreparedMemoryEntryKind::DirectMemory,
        op_count,
        entry_import.memory_effect_layout(),
        exit_contract,
    ))
}

fn arm_block_memory_candidate_has_importable_condition(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: ArmExecutionMode,
) -> bool {
    const ARM_ALWAYS_CONDITION: u32 = 0xE;
    if execution_mode != ArmExecutionMode::Arm {
        return true;
    }
    let Some(instruction_address) = block.first_block_memory_effect_address() else {
        return false;
    };
    arm_opcode_bits_at_address(rom_region, instruction_address)
        .map(|opcode_bits| opcode_bits >> 28 == ARM_ALWAYS_CONDITION)
        .unwrap_or(false)
}

fn dense_memory_candidate_has_back_edge_to_memory_body(block: &EffectGraphBlock) -> bool {
    let Some(first_memory_effect_address) = block.first_memory_effect_address() else {
        return false;
    };
    block
        .outgoing_edges()
        .iter()
        .filter_map(|edge| edge.target_address())
        .any(|target_address| target_address <= first_memory_effect_address)
}

pub(super) fn for_each_static_prepared_direct_memory_suffix_entry_import_from_dense_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    mut visit: impl FnMut(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport),
) {
    if block.outgoing_edges().is_empty()
        || !matches!(
            block.memory_effect_pattern(),
            EffectGraphMemoryEffectPattern::CopyCandidate | EffectGraphMemoryEffectPattern::FillCandidate | EffectGraphMemoryEffectPattern::TableInitCandidate
        )
    {
        return;
    }
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    if instruction_width == 0 {
        return;
    }
    let Some(first_memory_effect_address) = block.first_memory_effect_address() else {
        return;
    };
    let Some(body_end_address) = block.end_address_exclusive().checked_sub(instruction_width) else {
        return;
    };
    let mut suffix_address = first_memory_effect_address.saturating_add(instruction_width);
    while suffix_address < body_end_address {
        if instruction_has_memory_effect(rom_region, suffix_address, execution_mode) {
            let Some(op_count) =
                u16::try_from(((body_end_address - suffix_address) / instruction_width).min(GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT as u64))
                    .ok()
                    .filter(|op_count| *op_count != 0)
            else {
                return;
            };
            let Some(instruction_address) = u32::try_from(suffix_address).ok() else {
                return;
            };
            let exit_contract =
                static_prepared_memory_effect_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width);
            visit(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
                instruction_address,
                execution_mode,
                EffectGraphPreparedMemoryEntryKind::DirectMemory,
                op_count,
                EffectGraphMemoryEffectLayout::none(),
                exit_contract,
            ));
        }
        suffix_address = suffix_address.saturating_add(instruction_width);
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
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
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
        let terminal_instruction_address = block.end_address_exclusive().checked_sub(instruction_width)?;
        if !instruction_has_memory_effect(rom_region, terminal_instruction_address, execution_mode) {
            instruction_count_from_entry = instruction_count_from_entry.checked_sub(1)?;
            let prepared_end_address = u64::from(instruction_address).saturating_add((instruction_count_from_entry as u64).saturating_mul(instruction_width));
            if block.first_memory_effect_address()? >= prepared_end_address {
                return None;
            }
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

fn instruction_has_memory_effect(
    rom_region: EffectGraphExecutableRegion<'_>,
    instruction_address: u64,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> bool {
    match execution_mode {
        emulation_arm_core::ArmExecutionMode::Arm => arm_opcode_bits_at_address(rom_region, instruction_address)
            .map(|opcode_bits| {
                classify_arm_instruction(instruction_address, opcode_bits)
                    .memory_effect_kind()
                    .is_memory_effect()
            })
            .unwrap_or(false),
        emulation_arm_core::ArmExecutionMode::Thumb => thumb_opcode_bits_at_address(rom_region, instruction_address)
            .map(|opcode_bits| {
                classify_thumb_instruction(instruction_address, opcode_bits)
                    .memory_effect_kind()
                    .is_memory_effect()
            })
            .unwrap_or(false),
    }
}
