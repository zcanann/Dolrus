use super::batch_collection::RuntimeGbaEffectGraphPreparedImportOutput;
use super::exit_contracts::static_prepared_entry_fallthrough_program_counter;
use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_arm7tdmi_instruction_classification::classify_thumb_instruction;
use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_effect_graph_startup_instruction_facts::{
    RuntimeGbaEffectGraphAnalysisRange, local_offset_for_seed,
};
use crate::runtime_gba_effect_graph_startup_analysis::{
    THUMB_HIGH_REGISTER_BRANCH_EXCHANGE_BITS, THUMB_HIGH_REGISTER_CLASS_BITS, THUMB_HIGH_REGISTER_CLASS_MASK, THUMB_HIGH_REGISTER_DESTINATION_HIGH_BIT,
    THUMB_HIGH_REGISTER_OPERATION_MASK, gba_effect_graph_independent_range_partitioning,
};
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::{
    EffectGraphExecutableRegion, EffectGraphMemoryEffectKind, EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract,
    EffectGraphPreparedMemoryEntryKind,
};
use emulation_gba_machine::GbaMachineArm7tdmiPreparedBlockMemoryEntryImport;
use rayon::prelude::*;

pub(super) fn collect_static_thumb_block_transfer_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    ranges: &[RuntimeGbaEffectGraphAnalysisRange],
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    let rom_bytes = rom_region.current_values();
    if gba_effect_graph_independent_range_partitioning().should_run_parallel(ranges.len()) {
        return ranges
            .par_iter()
            .map(|range| RuntimeGbaEffectGraphPreparedImportOutput {
                static_prepared_register_entry_imports: Vec::new(),
                static_prepared_block_memory_entry_imports: collect_static_thumb_block_transfer_entry_imports_from_range(
                    rom_region.base_address(),
                    rom_bytes,
                    *range,
                ),
            })
            .collect();
    }

    vec![RuntimeGbaEffectGraphPreparedImportOutput {
        static_prepared_register_entry_imports: Vec::new(),
        static_prepared_block_memory_entry_imports: ranges
            .iter()
            .flat_map(|range| collect_static_thumb_block_transfer_entry_imports_from_range(rom_region.base_address(), rom_bytes, *range))
            .collect(),
    }]
}

fn collect_static_thumb_block_transfer_entry_imports_from_range(
    base_address: u64,
    rom_bytes: &[u8],
    range: RuntimeGbaEffectGraphAnalysisRange,
) -> Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    let mut imports = Vec::new();
    let mut byte_offset = range.start_byte_offset();
    while byte_offset.saturating_add(2) <= range.end_byte_offset() {
        let opcode = u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]);
        let terminal_opcode = thumb_opcode_bits_at_local_offset(rom_bytes, byte_offset.saturating_add(2), range.end_byte_offset());
        if let Some(entry_import) = static_thumb_block_transfer_entry_import(base_address + byte_offset as u64, opcode, terminal_opcode) {
            imports.push(entry_import);
        }
        byte_offset += 2;
    }
    imports
}

pub(super) fn collect_static_thumb_seeded_block_transfer_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    seed_addresses: &[u64],
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    let rom_bytes = rom_region.current_values();
    let aligned_byte_count = rom_bytes.len() & !1;
    if gba_effect_graph_independent_range_partitioning().should_run_parallel(seed_addresses.len()) {
        return seed_addresses
            .par_iter()
            .filter_map(|seed_address| {
                let byte_offset = local_offset_for_seed(rom_region, aligned_byte_count, *seed_address, 2)?;
                let opcode = u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]);
                let terminal_opcode = thumb_opcode_bits_at_local_offset(rom_bytes, byte_offset.saturating_add(2), aligned_byte_count);
                static_thumb_block_transfer_entry_import(*seed_address, opcode, terminal_opcode)
            })
            .map(|entry_import| RuntimeGbaEffectGraphPreparedImportOutput {
                static_prepared_register_entry_imports: Vec::new(),
                static_prepared_block_memory_entry_imports: vec![entry_import],
            })
            .collect();
    }

    let static_prepared_block_memory_entry_imports = seed_addresses
        .iter()
        .filter_map(|seed_address| {
            let byte_offset = local_offset_for_seed(rom_region, aligned_byte_count, *seed_address, 2)?;
            let opcode = u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]);
            let terminal_opcode = thumb_opcode_bits_at_local_offset(rom_bytes, byte_offset.saturating_add(2), aligned_byte_count);
            static_thumb_block_transfer_entry_import(*seed_address, opcode, terminal_opcode)
        })
        .collect();
    vec![RuntimeGbaEffectGraphPreparedImportOutput {
        static_prepared_register_entry_imports: Vec::new(),
        static_prepared_block_memory_entry_imports,
    }]
}

fn static_thumb_block_transfer_entry_import(
    address: u64,
    opcode: u16,
    terminal_opcode: Option<u16>,
) -> Option<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    if opcode & 0xF000 != 0xC000 && opcode & 0xF600 != 0xB400 {
        return None;
    }
    let instruction = classify_thumb_instruction(address, opcode);
    let shape = instruction.memory_operand_shape();
    let base_register_index = shape.base_register_index()?;
    if !shape.is_known()
        || !thumb_block_transfer_shape_can_import_as_prepared(
            instruction.memory_effect_kind(),
            base_register_index,
            shape.data_register_mask(),
            shape.block_transfer_increments_address(),
            shape.block_transfer_pre_indexes(),
        )
    {
        return None;
    }
    let instruction_address = u32::try_from(address).ok()?;
    let exit_contract = terminal_opcode
        .filter(|opcode_bits| thumb_branch_exchange_opcode_can_import_as_indirect_exit(*opcode_bits))
        .map(|opcode_bits| {
            EffectGraphPreparedExitContract::indirect_branch(
                u64::from(instruction_address) + u64::from(ArmExecutionMode::Thumb.instruction_width_bytes()),
                u32::from(opcode_bits),
            )
        })
        .unwrap_or_else(|| {
            EffectGraphPreparedExitContract::static_fallthrough(static_prepared_entry_fallthrough_program_counter(
                instruction_address,
                ArmExecutionMode::Thumb,
                1,
            ))
        });
    Some(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
        instruction_address,
        ArmExecutionMode::Thumb,
        EffectGraphPreparedMemoryEntryKind::BlockMemory,
        1,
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
        exit_contract,
    ))
}

fn thumb_opcode_bits_at_local_offset(
    rom_bytes: &[u8],
    byte_offset: usize,
    end_byte_offset: usize,
) -> Option<u16> {
    (byte_offset.saturating_add(2) <= end_byte_offset && byte_offset.saturating_add(2) <= rom_bytes.len())
        .then(|| u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]))
}

pub(super) const fn thumb_branch_exchange_opcode_can_import_as_indirect_exit(opcode_bits: u16) -> bool {
    opcode_bits & THUMB_HIGH_REGISTER_CLASS_MASK == THUMB_HIGH_REGISTER_CLASS_BITS
        && opcode_bits & THUMB_HIGH_REGISTER_OPERATION_MASK == THUMB_HIGH_REGISTER_BRANCH_EXCHANGE_BITS
        && opcode_bits & THUMB_HIGH_REGISTER_DESTINATION_HIGH_BIT == 0
}

fn thumb_block_transfer_shape_can_import_as_prepared(
    effect_kind: EffectGraphMemoryEffectKind,
    base_register_index: u8,
    register_list: u16,
    increment_address: bool,
    pre_index: bool,
) -> bool {
    const LOW_REGISTER_MASK: u16 = 0x00FF;
    const PUSH_REGISTER_MASK: u16 = LOW_REGISTER_MASK | (1u16 << 14);
    const POP_REGISTER_MASK: u16 = LOW_REGISTER_MASK | (1u16 << 15);
    if register_list == 0 {
        return false;
    }
    match effect_kind {
        EffectGraphMemoryEffectKind::BlockRead => {
            if !increment_address || pre_index {
                return false;
            }
            if base_register_index == 13 {
                return register_list & !POP_REGISTER_MASK == 0;
            }
            base_register_index <= 7 && register_list & !LOW_REGISTER_MASK == 0
        }
        EffectGraphMemoryEffectKind::BlockWrite => {
            if base_register_index == 13 {
                return !increment_address && pre_index && register_list & !PUSH_REGISTER_MASK == 0;
            }
            base_register_index <= 7
                && increment_address
                && !pre_index
                && register_list & !LOW_REGISTER_MASK == 0
                && register_list & (1u16 << base_register_index) == 0
        }
        _ => false,
    }
}
