use crate::runtime_gba_effect_graph_startup_analysis::runtime_gba_arm7tdmi_instruction_classification::thumb_conditional_branch_target;
use emulation_arm_core::ArmExecutionMode;
use emulation_common_effect_graph_representations::{EffectGraphMemoryEffectLayout, EffectGraphPreparedExitContract, EffectGraphPreparedMemoryEntryKind};
use emulation_gba_machine::GbaMachineArm7tdmiPreparedBlockMemoryEntryImport;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ThumbDirectReadOp {
    source_base_register_index: u8,
    data_register_index: u8,
    access_byte_width: u8,
    source_start_offset: u32,
}

pub(super) fn static_thumb_direct_memory_poll_loop_entry_import(
    base_address: u64,
    rom_bytes: &[u8],
    byte_offset: usize,
    end_byte_offset: usize,
) -> Option<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport> {
    let load_opcode = thumb_opcode_bits_at_byte_offset(rom_bytes, byte_offset, end_byte_offset)?;
    let compare_opcode = thumb_opcode_bits_at_byte_offset(rom_bytes, byte_offset.checked_add(2)?, end_byte_offset)?;
    let branch_opcode = thumb_opcode_bits_at_byte_offset(rom_bytes, byte_offset.checked_add(4)?, end_byte_offset)?;
    let direct_read = thumb_direct_read_op(load_opcode)?;
    if !thumb_cmp_immediate_uses_register(compare_opcode, direct_read.data_register_index) {
        return None;
    }
    if !thumb_conditional_branch_opcode(branch_opcode) {
        return None;
    }

    let instruction_address = base_address.checked_add(byte_offset as u64)?;
    let branch_instruction_address = base_address.checked_add(byte_offset.checked_add(4)? as u64)?;
    let branch_target_address = thumb_conditional_branch_target(branch_instruction_address, branch_opcode);
    if branch_target_address != instruction_address {
        return None;
    }

    Some(GbaMachineArm7tdmiPreparedBlockMemoryEntryImport::new_with_layout_and_exit_contract(
        u32::try_from(instruction_address).ok()?,
        ArmExecutionMode::Thumb,
        EffectGraphPreparedMemoryEntryKind::DirectMemory,
        2,
        EffectGraphMemoryEffectLayout::direct_read(
            direct_read.source_base_register_index,
            direct_read.data_register_index,
            direct_read.access_byte_width,
            direct_read.source_start_offset,
        ),
        EffectGraphPreparedExitContract::conditional_branch(
            branch_instruction_address,
            u32::from(branch_opcode),
            branch_instruction_address.checked_add(6)?,
            branch_target_address.checked_add(4)?,
        ),
    ))
}

fn thumb_opcode_bits_at_byte_offset(
    rom_bytes: &[u8],
    byte_offset: usize,
    end_byte_offset: usize,
) -> Option<u16> {
    if byte_offset.checked_add(2)? > end_byte_offset {
        return None;
    }
    Some(u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]))
}

const fn thumb_direct_read_op(opcode_bits: u16) -> Option<ThumbDirectReadOp> {
    if opcode_bits & 0xF800 == 0x6800 {
        return Some(ThumbDirectReadOp {
            source_base_register_index: ((opcode_bits >> 3) & 0x7) as u8,
            data_register_index: (opcode_bits & 0x7) as u8,
            access_byte_width: 4,
            source_start_offset: (((opcode_bits >> 6) & 0x1F) as u32) * 4,
        });
    }
    if opcode_bits & 0xF800 == 0x7800 {
        return Some(ThumbDirectReadOp {
            source_base_register_index: ((opcode_bits >> 3) & 0x7) as u8,
            data_register_index: (opcode_bits & 0x7) as u8,
            access_byte_width: 1,
            source_start_offset: ((opcode_bits >> 6) & 0x1F) as u32,
        });
    }
    if opcode_bits & 0xF800 == 0x8800 {
        return Some(ThumbDirectReadOp {
            source_base_register_index: ((opcode_bits >> 3) & 0x7) as u8,
            data_register_index: (opcode_bits & 0x7) as u8,
            access_byte_width: 2,
            source_start_offset: (((opcode_bits >> 6) & 0x1F) as u32) * 2,
        });
    }
    None
}

const fn thumb_cmp_immediate_uses_register(
    opcode_bits: u16,
    register_index: u8,
) -> bool {
    opcode_bits & 0xF800 == 0x2800 && ((opcode_bits >> 8) & 0x7) as u8 == register_index
}

const fn thumb_conditional_branch_opcode(opcode_bits: u16) -> bool {
    opcode_bits & 0xF000 == 0xD000 && opcode_bits & 0x0F00 != 0x0F00
}

#[cfg(test)]
mod tests {
    use super::static_thumb_direct_memory_poll_loop_entry_import;
    use crate::runtime_gba_effect_graph_startup_analysis::GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS;
    use emulation_common_effect_graph_representations::EffectGraphPreparedExitKind;

    #[test]
    fn static_thumb_direct_memory_poll_loop_imports_load_cmp_back_branch() {
        let mut rom_bytes = vec![0u8; 8];
        rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x28A1u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());
        rom_bytes[6..8].copy_from_slice(&0x4770u16.to_le_bytes());

        let entry_import = static_thumb_direct_memory_poll_loop_entry_import(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, &rom_bytes, 0, rom_bytes.len())
            .expect("expected Thumb direct-memory poll loop import");

        assert_eq!(entry_import.instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS as u32);
        assert_eq!(entry_import.op_count(), 2);
        let layout = entry_import.memory_effect_layout();
        assert!(layout.is_read_effect());
        assert_eq!(layout.source_base_register_index(), Some(3));
        assert_eq!(layout.data_register_index(), Some(0));
        assert_eq!(layout.access_byte_width(), 2);
        assert_eq!(layout.source_start_offset(), 0);
        let exit_contract = entry_import.exit_contract();
        assert_eq!(exit_contract.kind(), EffectGraphPreparedExitKind::ConditionalBranch);
        assert_eq!(exit_contract.terminal_instruction_address(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
        assert_eq!(exit_contract.terminal_opcode_bits(), 0xD1FC);
        assert_eq!(exit_contract.fallthrough_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 10);
        assert_eq!(exit_contract.taken_program_counter(), GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS + 4);
    }

    #[test]
    fn static_thumb_direct_memory_poll_loop_requires_cmp_to_loaded_register() {
        let mut rom_bytes = vec![0u8; 6];
        rom_bytes[0..2].copy_from_slice(&0x8818u16.to_le_bytes());
        rom_bytes[2..4].copy_from_slice(&0x29A1u16.to_le_bytes());
        rom_bytes[4..6].copy_from_slice(&0xD1FCu16.to_le_bytes());

        assert!(static_thumb_direct_memory_poll_loop_entry_import(GBA_EFFECT_GRAPH_ROM_BASE_ADDRESS, &rom_bytes, 0, rom_bytes.len()).is_none());
    }
}
