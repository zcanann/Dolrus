use super::batch_collection::{RuntimeGbaEffectGraphPreparedImportOutput, RuntimeGbaEffectGraphPreparedImportRawOutputs};
use super::thumb_block_transfers::{
    static_thumb_block_transfer_entry_import, static_thumb_store_multiple_loop_entry_import, thumb_opcode_bits_at_local_offset,
};
use super::thumb_copy_pairs::{static_thumb_single_register_block_copy_entry_import, thumb_opcode_can_start_single_register_block_copy};
use super::thumb_poll_loops::static_thumb_direct_memory_poll_loop_entry_import;
use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_effect_graph_startup_instruction_facts::{
    RuntimeGbaEffectGraphAnalysisRange, RuntimeGbaEffectGraphAnalysisRangeScratch, collect_linear_instruction_ranges_into_scratch, local_offset_for_seed,
};
use crate::runtime_gba_effect_graph_startup_analysis::{gba_effect_graph_independent_range_partitioning, gba_effect_graph_seed_import_partitioning};
use emulation_common_effect_graph_representations::EffectGraphExecutableRegion;
use emulation_gba_machine::GbaMachineArm7tdmiPreparedBlockMemoryEntryImport;
use rayon::prelude::*;

const THUMB_SEEDED_SPECIAL_BLOCK_TRANSFER_SCAN_BYTE_COUNT: usize = 16;
const THUMB_SEEDED_SPECIAL_POLL_LOOP_BACKSCAN_BYTE_COUNT: usize = 4;

pub(super) fn collect_static_thumb_special_block_memory_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    range_scratch: &mut RuntimeGbaEffectGraphAnalysisRangeScratch,
) -> RuntimeGbaEffectGraphPreparedImportRawOutputs {
    collect_linear_instruction_ranges_into_scratch(rom_region, 2, &mut range_scratch.thumb_ranges);
    let ranges = range_scratch.thumb_ranges.as_slice();
    let rom_bytes = rom_region.current_values();
    if gba_effect_graph_independent_range_partitioning().should_run_parallel(ranges.len()) {
        let output_batches: Vec<_> = ranges
            .par_iter()
            .map(|range| {
                RuntimeGbaEffectGraphPreparedImportOutput::from_self_contained_block_memory_entry_imports_if_non_empty(
                    collect_static_thumb_special_block_memory_entry_imports_from_range(rom_region.base_address(), rom_bytes, *range),
                )
            })
            .collect();
        return RuntimeGbaEffectGraphPreparedImportRawOutputs::from_optional_outputs(output_batches.into_boxed_slice());
    }

    RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
        ranges
            .iter()
            .filter_map(|range| {
                RuntimeGbaEffectGraphPreparedImportOutput::from_self_contained_block_memory_entry_imports_if_non_empty(
                    collect_static_thumb_special_block_memory_entry_imports_from_range(rom_region.base_address(), rom_bytes, *range),
                )
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    )
}

fn collect_static_thumb_special_block_memory_entry_imports_from_range(
    base_address: u64,
    rom_bytes: &[u8],
    range: RuntimeGbaEffectGraphAnalysisRange,
) -> Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    let mut imports = Vec::new();
    let mut byte_offset = range.start_byte_offset();
    while byte_offset.saturating_add(2) <= range.end_byte_offset() {
        let opcode = u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]);
        let terminal_opcode = thumb_opcode_bits_at_local_offset(rom_bytes, byte_offset.saturating_add(2), range.end_byte_offset());
        if let Some(entry_import) = static_thumb_direct_memory_poll_loop_entry_import(base_address, rom_bytes, byte_offset, range.end_byte_offset()) {
            imports.push(entry_import);
        } else if let Some(entry_import) = static_thumb_store_multiple_loop_entry_import(base_address, rom_bytes, byte_offset, range.end_byte_offset()) {
            imports.push(entry_import);
        } else if let Some(entry_import) = static_thumb_block_transfer_entry_import(base_address + byte_offset as u64, opcode, terminal_opcode) {
            imports.push(entry_import);
        }
        if byte_offset.saturating_add(4) <= range.end_byte_offset() && thumb_opcode_can_start_single_register_block_copy(opcode) {
            if let Some(entry_import) = static_thumb_single_register_block_copy_entry_import(base_address, rom_bytes, byte_offset, range.end_byte_offset()) {
                imports.push(entry_import);
            }
        }
        byte_offset += 2;
    }
    imports
}

pub(super) fn collect_static_thumb_seeded_special_block_memory_entry_imports(
    rom_region: EffectGraphExecutableRegion<'_>,
    seed_addresses: &[u64],
) -> RuntimeGbaEffectGraphPreparedImportRawOutputs {
    let rom_bytes = rom_region.current_values();
    let aligned_byte_count = rom_bytes.len() & !1;
    let partitioning = gba_effect_graph_seed_import_partitioning();
    if partitioning.should_run_parallel(seed_addresses.len()) {
        let output_batches: Vec<_> = seed_addresses
            .par_chunks(partitioning.target_items_per_partition())
            .map(|seed_addresses| {
                RuntimeGbaEffectGraphPreparedImportOutput::from_self_contained_block_memory_entry_imports_if_non_empty(
                    collect_static_thumb_seeded_special_block_memory_entry_imports_from_seed_addresses(
                        rom_region,
                        rom_bytes,
                        aligned_byte_count,
                        seed_addresses,
                    ),
                )
            })
            .collect();
        return RuntimeGbaEffectGraphPreparedImportRawOutputs::from_optional_outputs(output_batches.into_boxed_slice());
    }

    RuntimeGbaEffectGraphPreparedImportRawOutputs::from_outputs(
        seed_addresses
            .chunks(partitioning.target_items_per_partition())
            .filter_map(|seed_addresses| {
                RuntimeGbaEffectGraphPreparedImportOutput::from_self_contained_block_memory_entry_imports_if_non_empty(
                    collect_static_thumb_seeded_special_block_memory_entry_imports_from_seed_addresses(
                        rom_region,
                        rom_bytes,
                        aligned_byte_count,
                        seed_addresses,
                    ),
                )
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    )
}

fn collect_static_thumb_seeded_special_block_memory_entry_imports_from_seed_addresses(
    rom_region: EffectGraphExecutableRegion<'_>,
    rom_bytes: &[u8],
    aligned_byte_count: usize,
    seed_addresses: &[u64],
) -> Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    let mut imports = Vec::new();
    for seed_address in seed_addresses {
        if let Some(byte_offset) = local_offset_for_seed(rom_region, aligned_byte_count, *seed_address, 2) {
            collect_static_thumb_seeded_containing_poll_loop_entry_imports(rom_region.base_address(), rom_bytes, byte_offset, aligned_byte_count, &mut imports);
            collect_static_thumb_seeded_block_transfer_window_entry_imports(
                rom_region.base_address(),
                rom_bytes,
                byte_offset,
                aligned_byte_count,
                &mut imports,
            );
            let opcode = u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]);
            if thumb_opcode_can_start_single_register_block_copy(opcode)
                && let Some(entry_import) =
                    static_thumb_single_register_block_copy_entry_import(rom_region.base_address(), rom_bytes, byte_offset, aligned_byte_count)
            {
                imports.push(entry_import);
            }
        }
    }
    imports
}

fn collect_static_thumb_seeded_containing_poll_loop_entry_imports(
    base_address: u64,
    rom_bytes: &[u8],
    seed_byte_offset: usize,
    aligned_byte_count: usize,
    imports: &mut Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
) {
    let scan_start_byte_offset = seed_byte_offset.saturating_sub(THUMB_SEEDED_SPECIAL_POLL_LOOP_BACKSCAN_BYTE_COUNT) & !1;
    let mut byte_offset = scan_start_byte_offset;
    while byte_offset <= seed_byte_offset && byte_offset.saturating_add(6) <= aligned_byte_count {
        if let Some(entry_import) = static_thumb_direct_memory_poll_loop_entry_import(base_address, rom_bytes, byte_offset, aligned_byte_count) {
            push_unique_block_memory_entry_import(imports, entry_import);
        }
        byte_offset = byte_offset.saturating_add(2);
    }
}

fn collect_static_thumb_seeded_block_transfer_window_entry_imports(
    base_address: u64,
    rom_bytes: &[u8],
    seed_byte_offset: usize,
    aligned_byte_count: usize,
    imports: &mut Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
) {
    let scan_end_byte_offset = seed_byte_offset
        .saturating_add(THUMB_SEEDED_SPECIAL_BLOCK_TRANSFER_SCAN_BYTE_COUNT)
        .min(aligned_byte_count);
    let mut byte_offset = seed_byte_offset;
    while byte_offset.saturating_add(2) <= scan_end_byte_offset {
        let opcode = u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]);
        let terminal_opcode = thumb_opcode_bits_at_local_offset(rom_bytes, byte_offset.saturating_add(2), aligned_byte_count);
        if let Some(entry_import) = static_thumb_direct_memory_poll_loop_entry_import(base_address, rom_bytes, byte_offset, aligned_byte_count) {
            push_unique_block_memory_entry_import(imports, entry_import);
        } else if let Some(entry_import) = static_thumb_store_multiple_loop_entry_import(base_address, rom_bytes, byte_offset, aligned_byte_count) {
            imports.push(entry_import);
        } else if let Some(entry_import) = static_thumb_block_transfer_entry_import(base_address + byte_offset as u64, opcode, terminal_opcode) {
            imports.push(entry_import);
        }
        byte_offset = byte_offset.saturating_add(2);
    }
}

fn push_unique_block_memory_entry_import(
    imports: &mut Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
    entry_import: GbaMachineArm7tdmiPreparedBlockMemoryEntryImport,
) {
    if imports.iter().copied().any(|existing_import| {
        existing_import.instruction_address() == entry_import.instruction_address()
            && existing_import.execution_mode() == entry_import.execution_mode()
            && existing_import.kind() == entry_import.kind()
            && existing_import.op_count() == entry_import.op_count()
    }) {
        return;
    }
    imports.push(entry_import);
}

#[cfg(test)]
mod tests {
    use super::{collect_static_thumb_seeded_special_block_memory_entry_imports, collect_static_thumb_special_block_memory_entry_imports};
    use crate::runtime_gba_effect_graph_startup_analysis::GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS;
    use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_effect_graph_startup_instruction_facts::RuntimeGbaEffectGraphAnalysisRangeScratch;
    use emulation_common_effect_graph_representations::{
        EffectGraphExecutableRegion, EffectGraphExecutableRegionMutability, EffectGraphNormalizedRegion, EffectGraphPreparedExitKind,
    };

    #[test]
    fn seeded_thumb_special_imports_group_parallel_seed_chunks() {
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

        let outputs = collect_static_thumb_seeded_special_block_memory_entry_imports(rom_region, &seed_addresses);
        let import_count: usize = outputs
            .outputs()
            .iter()
            .map(|output| output.block_memory_entry_import_count())
            .sum();

        assert_eq!(outputs.outputs().len(), 2);
        assert_eq!(import_count, SEED_COUNT * 9);
    }

    #[test]
    fn seeded_thumb_special_imports_nearby_block_transfers_after_seed_pc() {
        let mut rom_bytes = vec![0u8; 12];
        rom_bytes[0..2].copy_from_slice(&0x2000u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x2100u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xC101u16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x2200u16.to_le_bytes());
        rom_bytes[8..10].copy_from_slice(&0xBD00u16.to_le_bytes());
        rom_bytes[10..12].copy_from_slice(&0x2300u16.to_le_bytes());
        let rom_region = EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, rom_bytes.len() as u64),
            &rom_bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        );

        let outputs = collect_static_thumb_seeded_special_block_memory_entry_imports(rom_region, &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS]);
        let imports: Vec<_> = outputs
            .outputs()
            .iter()
            .flat_map(|output| {
                output
                    .static_prepared_block_memory_entry_imports()
                    .iter()
                    .copied()
            })
            .collect();

        assert_eq!(imports.len(), 2);
        assert_eq!(imports[0].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 4);
        assert_eq!(imports[1].instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32 + 8);
    }

    #[test]
    fn seeded_thumb_special_imports_store_multiple_subtract_branch_loop() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..2].copy_from_slice(&0xC004u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x3904u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());
        let rom_region = EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, rom_bytes.len() as u64),
            &rom_bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        );

        let outputs = collect_static_thumb_seeded_special_block_memory_entry_imports(rom_region, &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS]);
        let imports: Vec<_> = outputs
            .outputs()
            .iter()
            .flat_map(|output| {
                output
                    .static_prepared_block_memory_entry_imports()
                    .iter()
                    .copied()
            })
            .collect();

        assert_eq!(imports.len(), 1);
        let entry_import = imports[0];
        assert_eq!(entry_import.instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(entry_import.op_count(), 2);
        assert_eq!(
            entry_import
                .memory_effect_layout()
                .destination_base_register_index(),
            Some(0)
        );
        assert_eq!(entry_import.memory_effect_layout().data_register_mask(), 1u16 << 2);
        assert_eq!(entry_import.memory_effect_layout().transfer_byte_count(), 4);
        let exit_contract = entry_import.exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xD1FC);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 10);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
    }

    #[test]
    fn seeded_thumb_special_imports_poll_loop_when_seed_hits_terminal_branch() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());
        let rom_region = EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, rom_bytes.len() as u64),
            &rom_bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        );

        let outputs = collect_static_thumb_seeded_special_block_memory_entry_imports(rom_region, &[GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4]);
        let imports: Vec<_> = outputs
            .outputs()
            .iter()
            .flat_map(|output| {
                output
                    .static_prepared_block_memory_entry_imports()
                    .iter()
                    .copied()
            })
            .collect();

        assert_eq!(imports.len(), 1);
        let entry_import = imports[0];
        assert_eq!(entry_import.instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(entry_import.op_count(), 2);
        assert_eq!(entry_import.memory_effect_layout().source_base_register_index(), Some(3));
        assert_eq!(entry_import.memory_effect_layout().data_register_index(), Some(0));
        let exit_contract = entry_import.exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xD1FC);
    }

    #[test]
    fn static_thumb_special_imports_package_store_multiple_loops_for_selection() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..2].copy_from_slice(&0xC004u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x3904u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());
        let rom_region = EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, rom_bytes.len() as u64),
            &rom_bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        );
        let mut range_scratch = RuntimeGbaEffectGraphAnalysisRangeScratch::default();

        let outputs = collect_static_thumb_special_block_memory_entry_imports(rom_region, &mut range_scratch);

        assert_eq!(outputs.outputs().len(), 1);
        let output = &outputs.outputs()[0];
        assert_eq!(output.block_memory_entry_import_count(), 1);
        assert_eq!(output.package_candidates().len(), 1);
        assert_eq!(output.package_candidates()[0].instruction_count(), 2);
        assert!(output.package_candidates()[0].is_dependency_complete_memory_package());
    }

    #[test]
    fn static_thumb_special_imports_package_direct_memory_poll_loops_for_selection() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());
        let rom_region = EffectGraphExecutableRegion::new(
            EffectGraphNormalizedRegion::new(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, rom_bytes.len() as u64),
            &rom_bytes,
            EffectGraphExecutableRegionMutability::Immutable,
            0,
        );
        let mut range_scratch = RuntimeGbaEffectGraphAnalysisRangeScratch::default();

        let outputs = collect_static_thumb_special_block_memory_entry_imports(rom_region, &mut range_scratch);

        assert_eq!(outputs.outputs().len(), 1);
        let output = &outputs.outputs()[0];
        assert_eq!(output.block_memory_entry_import_count(), 1);
        assert_eq!(output.package_candidates().len(), 1);
        assert_eq!(output.package_candidates()[0].instruction_count(), 2);
        assert!(output.package_candidates()[0].is_dependency_complete_memory_package());
    }
}
