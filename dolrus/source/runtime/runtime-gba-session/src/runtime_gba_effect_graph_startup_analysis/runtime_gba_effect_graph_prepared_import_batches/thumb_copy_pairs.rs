use super::batch_collection::RuntimeGbaEffectGraphPreparedImportOutput;
use super::exit_contracts::static_prepared_entry_fallthrough_program_counter;
use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_arm7tdmi_instruction_classification::thumb_conditional_branch_target;
use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_effect_graph_startup_instruction_facts::{
    RuntimeGbaEffectGraphAnalysisRange, local_offset_for_seed,
};
use crate::runtime_gba_effect_graph_startup_analysis::{
    GBA_EFFECT_GRAPH_THUMB_COPY_PAIR_MAX_PAIR_COUNT, GBA_EFFECT_GRAPH_THUMB_COPY_PAIR_MIN_PAIR_COUNT, THUMB_BLOCK_TRANSFER_OPCODE_MASK,
    THUMB_LOAD_MULTIPLE_OPCODE_BITS, THUMB_STORE_MULTIPLE_OPCODE_BITS, gba_effect_graph_independent_range_partitioning,
    gba_effect_graph_seed_import_partitioning,
};
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::{
    EffectGraphExecutableRegion, EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract, EffectGraphPreparedMemoryEntryKind,
};
use emulation_gba_machine::GbaMachineArm7tdmiPreparedBlockMemoryEntryImport;
use rayon::prelude::*;

pub(super) fn collect_static_thumb_single_register_block_copy_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    ranges: &[RuntimeGbaEffectGraphAnalysisRange],
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    let rom_bytes = rom_region.current_values();
    if gba_effect_graph_independent_range_partitioning().should_run_parallel(ranges.len()) {
        return ranges
            .par_iter()
            .map(|range| RuntimeGbaEffectGraphPreparedImportOutput {
                static_prepared_register_entry_imports: Vec::new(),
                static_prepared_block_memory_entry_imports: collect_static_thumb_single_register_block_copy_entry_imports_from_range(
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
            .flat_map(|range| collect_static_thumb_single_register_block_copy_entry_imports_from_range(rom_region.base_address(), rom_bytes, *range))
            .collect(),
    }]
}

fn collect_static_thumb_single_register_block_copy_entry_imports_from_range(
    base_address: u64,
    rom_bytes: &[u8],
    range: RuntimeGbaEffectGraphAnalysisRange,
) -> Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    let mut imports = Vec::new();
    let mut byte_offset = range.start_byte_offset();
    while byte_offset.saturating_add(4) <= range.end_byte_offset() {
        if let Some(entry_import) = static_thumb_single_register_block_copy_entry_import(base_address, rom_bytes, byte_offset, range.end_byte_offset()) {
            imports.push(entry_import);
        }
        byte_offset += 2;
    }
    imports
}

pub(super) fn collect_static_thumb_seeded_single_register_block_copy_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    seed_addresses: &[u64],
) -> Vec<RuntimeGbaEffectGraphPreparedImportOutput> {
    let rom_bytes = rom_region.current_values();
    let aligned_byte_count = rom_bytes.len() & !1;
    let partitioning = gba_effect_graph_seed_import_partitioning();
    if partitioning.should_run_parallel(seed_addresses.len()) {
        return seed_addresses
            .par_chunks(partitioning.target_items_per_partition())
            .map(|seed_addresses| RuntimeGbaEffectGraphPreparedImportOutput {
                static_prepared_register_entry_imports: Vec::new(),
                static_prepared_block_memory_entry_imports: collect_static_thumb_seeded_single_register_block_copy_entry_imports_from_seed_addresses(
                    rom_region,
                    rom_bytes,
                    aligned_byte_count,
                    seed_addresses,
                ),
            })
            .filter(|output| !output.static_prepared_block_memory_entry_imports.is_empty())
            .collect();
    }

    let static_prepared_block_memory_entry_imports =
        collect_static_thumb_seeded_single_register_block_copy_entry_imports_from_seed_addresses(rom_region, rom_bytes, aligned_byte_count, seed_addresses);
    vec![RuntimeGbaEffectGraphPreparedImportOutput {
        static_prepared_register_entry_imports: Vec::new(),
        static_prepared_block_memory_entry_imports,
    }]
}

fn collect_static_thumb_seeded_single_register_block_copy_entry_imports_from_seed_addresses(
    rom_region: EffectGraphExecutableRegion<'_>,
    rom_bytes: &[u8],
    aligned_byte_count: usize,
    seed_addresses: &[u64],
) -> Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    seed_addresses
        .iter()
        .filter_map(|seed_address| {
            let byte_offset = local_offset_for_seed(rom_region, aligned_byte_count, *seed_address, 2)?;
            static_thumb_single_register_block_copy_entry_import(rom_region.base_address(), rom_bytes, byte_offset, aligned_byte_count)
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ThumbSingleRegisterBlockTransferShape {
    base_register_index: u8,
    data_register_index: u8,
}

fn static_thumb_single_register_block_copy_entry_import(
    base_address: u64,
    rom_bytes: &[u8],
    byte_offset: usize,
    end_byte_offset: usize,
) -> Option<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    let (source_base_register_index, destination_base_register_index, data_register_index) = static_thumb_block_copy_pair_shape(rom_bytes, byte_offset)?;
    if source_base_register_index == destination_base_register_index {
        return None;
    }

    let bounded_end_offset = end_byte_offset.min(rom_bytes.len() & !1);
    let mut pair_count = 1usize;
    while pair_count < GBA_EFFECT_GRAPH_THUMB_COPY_PAIR_MAX_PAIR_COUNT {
        let pair_byte_offset = byte_offset.saturating_add(pair_count.saturating_mul(4));
        if pair_byte_offset.saturating_add(4) > bounded_end_offset {
            break;
        }
        if static_thumb_block_copy_pair_shape(rom_bytes, pair_byte_offset)
            != Some((source_base_register_index, destination_base_register_index, data_register_index))
        {
            break;
        }
        pair_count = pair_count.saturating_add(1);
    }
    if pair_count < GBA_EFFECT_GRAPH_THUMB_COPY_PAIR_MIN_PAIR_COUNT {
        return None;
    }

    let instruction_address = u32::try_from(base_address.checked_add(byte_offset as u64)?).ok()?;
    let copy_pair_op_count = pair_count.checked_mul(2)?;
    let (op_count, exit_contract) = static_thumb_single_register_block_copy_loop_exit_contract(
        base_address,
        rom_bytes,
        byte_offset,
        bounded_end_offset,
        copy_pair_op_count,
        instruction_address,
        source_base_register_index,
        destination_base_register_index,
        data_register_index,
    )
    .unwrap_or((
        u16::try_from(copy_pair_op_count).ok()?,
        EffectGraphPreparedExitContract::static_fallthrough(static_prepared_entry_fallthrough_program_counter(
            instruction_address,
            ArmExecutionMode::Thumb,
            u16::try_from(copy_pair_op_count).ok()?,
        )),
    ));
    Some(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
        instruction_address,
        ArmExecutionMode::Thumb,
        EffectGraphPreparedMemoryEntryKind::BlockMemory,
        op_count,
        EffectGraphMemoryEffectLayout::copy(
            source_base_register_index,
            destination_base_register_index,
            data_register_index,
            4,
            pair_count as u32,
            0,
            0,
        ),
        exit_contract,
    ))
}

fn static_thumb_single_register_block_copy_loop_exit_contract(
    base_address: u64,
    rom_bytes: &[u8],
    byte_offset: usize,
    end_byte_offset: usize,
    copy_pair_op_count: usize,
    instruction_address: u32,
    source_base_register_index: u8,
    destination_base_register_index: u8,
    data_register_index: u8,
) -> Option<(u16, EffectGraphPreparedExitContract)> {
    let subtract_byte_offset = byte_offset.checked_add(copy_pair_op_count.checked_mul(2)?)?;
    let compare_byte_offset = subtract_byte_offset.checked_add(2)?;
    let branch_byte_offset = compare_byte_offset.checked_add(2)?;
    if branch_byte_offset.checked_add(2)? > end_byte_offset {
        return None;
    }
    let subtract_opcode = u16::from_le_bytes([
        rom_bytes[subtract_byte_offset],
        rom_bytes[subtract_byte_offset + 1],
    ]);
    let compare_opcode = u16::from_le_bytes([
        rom_bytes[compare_byte_offset],
        rom_bytes[compare_byte_offset + 1],
    ]);
    let loop_register_index = static_thumb_subtract_compare_immediate_loop_register(subtract_opcode, compare_opcode)?;
    if loop_register_index == source_base_register_index || loop_register_index == destination_base_register_index || loop_register_index == data_register_index
    {
        return None;
    }
    let branch_opcode = u16::from_le_bytes([rom_bytes[branch_byte_offset], rom_bytes[branch_byte_offset + 1]]);
    if branch_opcode & 0xFF00 != 0xD800 {
        return None;
    }
    let branch_instruction_address = base_address.checked_add(branch_byte_offset as u64)?;
    let branch_target_address = thumb_conditional_branch_target(branch_instruction_address, branch_opcode);
    if branch_target_address != u64::from(instruction_address) {
        return None;
    }
    let op_count = u16::try_from(copy_pair_op_count.checked_add(2)?).ok()?;
    let expected_branch_address = u64::from(instruction_address).checked_add(u64::from(op_count).checked_mul(2)?)?;
    if branch_instruction_address != expected_branch_address {
        return None;
    }
    Some((
        op_count,
        EffectGraphPreparedExitContract::conditional_branch(
            branch_instruction_address,
            u32::from(branch_opcode),
            branch_instruction_address.checked_add(4)?,
            branch_target_address.checked_add(4)?,
        ),
    ))
}

fn static_thumb_subtract_compare_immediate_loop_register(
    subtract_opcode: u16,
    compare_opcode: u16,
) -> Option<u8> {
    if subtract_opcode & 0xF800 != 0x3800 || compare_opcode & 0xF800 != 0x2800 {
        return None;
    }
    let subtract_register_index = ((subtract_opcode >> 8) & 0x7) as u8;
    let compare_register_index = ((compare_opcode >> 8) & 0x7) as u8;
    let subtract_immediate = subtract_opcode & 0x00FF;
    let compare_immediate = compare_opcode & 0x00FF;
    (subtract_register_index == compare_register_index && subtract_immediate > compare_immediate).then_some(subtract_register_index)
}

fn static_thumb_block_copy_pair_shape(
    rom_bytes: &[u8],
    byte_offset: usize,
) -> Option<(u8, u8, u8)> {
    if byte_offset.saturating_add(4) > rom_bytes.len() {
        return None;
    }
    let load_opcode = u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]);
    let store_opcode = u16::from_le_bytes([rom_bytes[byte_offset + 2], rom_bytes[byte_offset + 3]]);
    let load_shape = thumb_single_register_block_transfer_shape(load_opcode, THUMB_LOAD_MULTIPLE_OPCODE_BITS)?;
    let store_shape = thumb_single_register_block_transfer_shape(store_opcode, THUMB_STORE_MULTIPLE_OPCODE_BITS)?;
    if load_shape.data_register_index != store_shape.data_register_index {
        return None;
    }
    Some((load_shape.base_register_index, store_shape.base_register_index, load_shape.data_register_index))
}

fn thumb_single_register_block_transfer_shape(
    opcode: u16,
    expected_opcode_bits: u16,
) -> Option<ThumbSingleRegisterBlockTransferShape> {
    if opcode & THUMB_BLOCK_TRANSFER_OPCODE_MASK != expected_opcode_bits {
        return None;
    }
    let register_mask = opcode & 0x00FF;
    if register_mask.count_ones() != 1 {
        return None;
    }
    let base_register_index = ((opcode >> 8) & 0x7) as u8;
    let data_register_index = register_mask.trailing_zeros() as u8;
    if base_register_index == data_register_index {
        return None;
    }
    Some(ThumbSingleRegisterBlockTransferShape {
        base_register_index,
        data_register_index,
    })
}

#[cfg(test)]
mod tests {
    use super::collect_static_thumb_seeded_single_register_block_copy_entry_imports;
    use crate::runtime_gba_effect_graph_startup_analysis::GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS;
    use emulation_common_effect_graph_representations::{EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphNormalizedRegion};

    #[test]
    fn seeded_thumb_copy_pair_imports_group_parallel_seed_chunks() {
        const SEED_COUNT: usize = 65;
        const COPY_SEQUENCE_BYTE_COUNT: usize = 16;
        let mut rom_bytes = vec![0u8; SEED_COUNT * COPY_SEQUENCE_BYTE_COUNT];
        let mut seed_addresses = Vec::with_capacity(SEED_COUNT);
        for seed_index in 0..SEED_COUNT {
            let sequence_offset = seed_index * COPY_SEQUENCE_BYTE_COUNT;
            seed_addresses.push(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + sequence_offset as u64);
            for pair_offset in (sequence_offset..sequence_offset + COPY_SEQUENCE_BYTE_COUNT).step_by(4) {
                rom_bytes[pair_offset..pair_offset + 2].copy_from_slice(&0xCB01u16.to_le_bytes());
                rom_bytes[pair_offset + 2..pair_offset + 4].copy_from_slice(&0xC101u16.to_le_bytes());
            }
        }
        let rom_region = EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, rom_bytes.len() as u64),
            &rom_bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        );

        let outputs = collect_static_thumb_seeded_single_register_block_copy_entry_imports(rom_region, &seed_addresses);
        let import_count: usize = outputs
            .iter()
            .map(|output| output.static_prepared_block_memory_entry_imports.len())
            .sum();

        assert_eq!(outputs.len(), 2);
        assert_eq!(import_count, SEED_COUNT);
    }
}
