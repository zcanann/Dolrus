use super::exit_contracts::{static_prepared_entry_fallthrough_program_counter, static_prepared_terminal_branch_exit_contract};
use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_arm7tdmi_instruction_classification::{
    arm_opcode_bits_at_address, classify_arm_instruction, classify_thumb_instruction, thumb_opcode_bits_at_address,
};
use emulation_common_effect_graph_representations::{
    EffectGraphBlock, EffectGraphExecutableRegion, EffectGraphMemoryEffectPattern, EffectGraphPreparedExitContract,
};
use emulation_gba_machine::{GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT, GbaMachineArm7tdmiPreparedRegisterEntryImport};

pub(super) fn static_prepared_register_entry_import_from_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiPreparedRegisterEntryImport> {
    if block.has_memory_effect()
        || (!block.is_straight_line_optimizable_candidate()
            && block.outgoing_edges().is_empty()
            && !isolated_single_thumb_shift_immediate_block_is_static_preparable(rom_region, block, execution_mode))
    {
        return None;
    }
    let instruction_address = u32::try_from(block.start_address()).ok()?;
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    let instruction_count_from_entry = static_prepared_register_instruction_count_from_entry(block)?;
    let op_count = u16::try_from(instruction_count_from_entry).ok()?;
    let exit_contract = static_prepared_register_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width);
    Some(GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
        instruction_address,
        execution_mode,
        op_count,
        exit_contract,
    ))
}

pub(super) fn for_each_static_prepared_register_suffix_entry_import_from_memory_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    visit: impl FnMut(GbaMachineArm7tdmiPreparedRegisterEntryImport),
) {
    visit_static_prepared_register_suffix_entry_imports_from_memory_block(rom_region, block, execution_mode, visit);
}

fn isolated_single_thumb_shift_immediate_block_is_static_preparable(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> bool {
    if execution_mode != emulation_arm_core::ArmExecutionMode::Thumb || block.instruction_count() != 1 || !block.outgoing_edges().is_empty() {
        return false;
    }

    if block
        .start_address()
        .checked_sub(2)
        .and_then(|previous_address| thumb_opcode_bits_at_address(rom_region, previous_address))
        .is_some_and(thumb_branch_with_link_prefix_opcode_is_static_continuation_owner)
    {
        return false;
    }

    thumb_opcode_bits_at_address(rom_region, block.start_address()).is_some_and(thumb_shift_immediate_opcode_is_static_preparable)
}

const fn thumb_shift_immediate_opcode_is_static_preparable(opcode_bits: u16) -> bool {
    opcode_bits & 0xE000 == 0x0000 && opcode_bits & 0x1800 != 0x1800
}

const fn thumb_branch_with_link_prefix_opcode_is_static_continuation_owner(opcode_bits: u16) -> bool {
    opcode_bits & 0xF800 == 0xF000
}

pub(super) fn static_prepared_register_prefix_entry_import_from_memory_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiPreparedRegisterEntryImport> {
    if !block.has_memory_effect() {
        return None;
    }
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    if instruction_width == 0 {
        return None;
    }
    let first_memory_effect_address = block.first_memory_effect_address()?;
    if first_memory_effect_address <= block.start_address() {
        return None;
    }
    let instruction_count_from_entry = usize::try_from(first_memory_effect_address.saturating_sub(block.start_address()) / instruction_width)
        .ok()?
        .min(GBA_ARM7TDMI_PREPARED_DIRECT_MEMORY_MAX_OP_COUNT);
    let op_count = u16::try_from(instruction_count_from_entry).ok()?;
    if op_count == 0 {
        return None;
    }
    let instruction_address = u32::try_from(block.start_address()).ok()?;
    let exit_contract = static_prepared_register_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width);
    Some(GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
        instruction_address,
        execution_mode,
        op_count,
        exit_contract,
    ))
}

pub(super) fn for_each_static_prepared_register_suffix_entry_import_from_non_optimizable_register_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    visit: impl FnMut(GbaMachineArm7tdmiPreparedRegisterEntryImport),
) {
    visit_static_prepared_register_suffix_entry_imports_from_non_optimizable_register_block(rom_region, block, execution_mode, visit);
}

fn visit_static_prepared_register_suffix_entry_imports_from_non_optimizable_register_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    mut visit: impl FnMut(GbaMachineArm7tdmiPreparedRegisterEntryImport),
) {
    if block.has_memory_effect() || block.is_straight_line_optimizable_candidate() || block.outgoing_edges().is_empty() {
        return;
    }
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    if instruction_width == 0 {
        return;
    }
    let Some(body_end_address) = static_prepared_register_suffix_body_end_address(block, instruction_width) else {
        return;
    };
    let mut suffix_address = block.start_address().saturating_add(instruction_width);
    while suffix_address < body_end_address {
        let Some(op_count) = u16::try_from((body_end_address - suffix_address) / instruction_width).ok() else {
            break;
        };
        if op_count == 0 {
            break;
        }
        let Some(instruction_address) = u32::try_from(suffix_address).ok() else {
            break;
        };
        let exit_contract = static_prepared_register_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width);
        visit(GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
            instruction_address,
            execution_mode,
            op_count,
            exit_contract,
        ));
        suffix_address = suffix_address.saturating_add(instruction_width);
    }
}

fn visit_static_prepared_register_suffix_entry_imports_from_memory_block(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    mut visit: impl FnMut(GbaMachineArm7tdmiPreparedRegisterEntryImport),
) {
    let can_import_suffix = block.is_straight_line_optimizable_candidate() || !block.outgoing_edges().is_empty();
    if !can_import_suffix || !block.has_memory_effect() || !memory_effect_pattern_allows_register_suffix(block.memory_effect_pattern()) {
        return;
    }
    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    if instruction_width == 0 {
        return;
    }
    let Some(body_end_address) = static_prepared_register_suffix_body_end_address(block, instruction_width) else {
        return;
    };
    let Some(last_memory_effect_address) = static_prepared_last_memory_effect_address_before_body_end(rom_region, block, execution_mode, body_end_address)
    else {
        return;
    };
    let mut suffix_address = last_memory_effect_address.saturating_add(instruction_width);
    while suffix_address < body_end_address {
        let Some(op_count) = u16::try_from((body_end_address - suffix_address) / instruction_width).ok() else {
            break;
        };
        if op_count == 0 {
            break;
        }
        let Some(instruction_address) = u32::try_from(suffix_address).ok() else {
            break;
        };
        let exit_contract = static_prepared_register_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width);
        visit(GbaMachineArm7tdmiPreparedRegisterEntryImport::new_with_exit_contract(
            instruction_address,
            execution_mode,
            op_count,
            exit_contract,
        ));
        suffix_address = suffix_address.saturating_add(instruction_width);
    }
}

const fn memory_effect_pattern_allows_register_suffix(memory_effect_pattern: EffectGraphMemoryEffectPattern) -> bool {
    matches!(
        memory_effect_pattern,
        EffectGraphMemoryEffectPattern::GenericMemoryEffect
            | EffectGraphMemoryEffectPattern::CopyCandidate
            | EffectGraphMemoryEffectPattern::FillCandidate
            | EffectGraphMemoryEffectPattern::TableInitCandidate
    )
}

fn static_prepared_register_suffix_body_end_address(
    block: &EffectGraphBlock,
    instruction_width: u64,
) -> Option<u64> {
    if block.outgoing_edges().is_empty() {
        return Some(block.end_address_exclusive());
    }
    block.end_address_exclusive().checked_sub(instruction_width)
}

fn static_prepared_last_memory_effect_address_before_body_end(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    body_end_address: u64,
) -> Option<u64> {
    if let Some(last_memory_effect_address) = block
        .last_memory_effect_address()
        .filter(|last_memory_effect_address| *last_memory_effect_address < body_end_address)
    {
        return Some(last_memory_effect_address);
    }

    let instruction_width = u64::from(execution_mode.instruction_width_bytes());
    let mut address = block.start_address();
    let mut last_memory_effect_address = None;
    while address < body_end_address {
        let has_memory_effect = match execution_mode {
            emulation_arm_core::ArmExecutionMode::Arm => arm_opcode_bits_at_address(rom_region, address)
                .map(|opcode_bits| {
                    classify_arm_instruction(address, opcode_bits)
                        .memory_effect_kind()
                        .is_memory_effect()
                })
                .unwrap_or(false),
            emulation_arm_core::ArmExecutionMode::Thumb => thumb_opcode_bits_at_address(rom_region, address)
                .map(|opcode_bits| {
                    classify_thumb_instruction(address, opcode_bits)
                        .memory_effect_kind()
                        .is_memory_effect()
                })
                .unwrap_or(false),
        };
        if has_memory_effect {
            last_memory_effect_address = Some(address);
        }
        address = address.saturating_add(instruction_width);
    }
    last_memory_effect_address
}

fn static_prepared_register_instruction_count_from_entry(block: &EffectGraphBlock) -> Option<usize> {
    let mut instruction_count_from_entry = block.instruction_count();
    if !block.outgoing_edges().is_empty() {
        instruction_count_from_entry = instruction_count_from_entry.checked_sub(1)?;
    }
    (instruction_count_from_entry != 0).then_some(instruction_count_from_entry)
}

fn static_prepared_register_exit_contract(
    rom_region: EffectGraphExecutableRegion<'_>,
    block: &EffectGraphBlock,
    instruction_address: u32,
    execution_mode: emulation_arm_core::ArmExecutionMode,
    op_count: u16,
    instruction_width: u64,
) -> EffectGraphPreparedExitContract {
    if let Some(exit_contract) =
        static_prepared_terminal_branch_exit_contract(rom_region, block, instruction_address, execution_mode, op_count, instruction_width)
    {
        return exit_contract;
    }
    EffectGraphPreparedExitContract::static_fallthrough(static_prepared_entry_fallthrough_program_counter(instruction_address, execution_mode, op_count))
}
