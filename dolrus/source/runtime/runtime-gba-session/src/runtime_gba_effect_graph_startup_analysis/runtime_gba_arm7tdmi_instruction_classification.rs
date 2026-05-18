use super::runtime_gba_effect_graph_startup_instruction_facts::local_offset_for_seed;
use emulation_common_effect_graph_representations::{
    EffectGraphEdge, EffectGraphExecutableRegion, EffectGraphInstructionClass, EffectGraphInstructionEdges, EffectGraphInstructionFacts,
    EffectGraphMemoryEffectKind, EffectGraphMemoryOperandShape, EffectInstructionSet,
};

pub(super) fn thumb_opcode_bits_at_address(
    rom_region: EffectGraphExecutableRegion<'_>,
    instruction_address: u64,
) -> Option<u16> {
    let rom_bytes = rom_region.current_values();
    let aligned_byte_count = rom_bytes.len() & !1;
    let byte_offset = local_offset_for_seed(rom_region, aligned_byte_count, instruction_address, 2)?;
    Some(u16::from_le_bytes([rom_bytes[byte_offset], rom_bytes[byte_offset + 1]]))
}

pub(super) fn arm_opcode_bits_at_address(
    rom_region: EffectGraphExecutableRegion<'_>,
    instruction_address: u64,
) -> Option<u32> {
    let rom_bytes = rom_region.current_values();
    let aligned_byte_count = rom_bytes.len() & !3;
    let byte_offset = local_offset_for_seed(rom_region, aligned_byte_count, instruction_address, 4)?;
    Some(u32::from_le_bytes([
        rom_bytes[byte_offset],
        rom_bytes[byte_offset + 1],
        rom_bytes[byte_offset + 2],
        rom_bytes[byte_offset + 3],
    ]))
}

pub(super) fn classify_arm_instruction_from_bytes(
    address: u64,
    bytes: &[u8],
) -> EffectGraphInstructionFacts {
    classify_arm_instruction(address, u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

pub(super) fn classify_arm_instruction(
    address: u64,
    opcode: u32,
) -> EffectGraphInstructionFacts {
    let fallthrough = Some(address + 4);
    if opcode & 0x0FFF_FFF0 == 0x012F_FF10 {
        let register_number = opcode & 0xF;
        let (class, edge) = if register_number == 14 {
            (EffectGraphInstructionClass::Return, EffectGraphEdge::return_edge())
        } else {
            (EffectGraphInstructionClass::Branch, EffectGraphEdge::indirect_branch())
        };
        return arm_instruction(address, class, None, EffectGraphInstructionEdges::one(edge));
    }

    if opcode & 0x0F00_0000 == 0x0F00_0000 {
        return arm_instruction(
            address,
            EffectGraphInstructionClass::System,
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::trap()),
        );
    }

    if opcode & 0x0E00_0000 == 0x0A00_0000 {
        let target_address = arm_branch_target(address, opcode);
        let is_link = opcode & (1 << 24) != 0;
        let is_unconditional = opcode >> 28 == 0xE;
        if is_link {
            return arm_instruction(
                address,
                EffectGraphInstructionClass::Call,
                fallthrough,
                EffectGraphInstructionEdges::two(EffectGraphEdge::call(Some(target_address)), EffectGraphEdge::fallthrough(address + 4)),
            );
        }
        if is_unconditional {
            return arm_instruction(
                address,
                EffectGraphInstructionClass::Branch,
                None,
                EffectGraphInstructionEdges::one(EffectGraphEdge::branch(target_address)),
            );
        }
        return arm_instruction(
            address,
            EffectGraphInstructionClass::Branch,
            fallthrough,
            EffectGraphInstructionEdges::two(EffectGraphEdge::conditional_branch(target_address), EffectGraphEdge::fallthrough(address + 4)),
        );
    }

    if opcode & 0x0E00_0000 == 0x0800_0000 {
        let loads_program_counter = opcode & (1 << 20) != 0 && opcode & (1 << 15) != 0;
        let memory_effect_kind = if opcode & (1 << 20) != 0 {
            EffectGraphMemoryEffectKind::BlockRead
        } else {
            EffectGraphMemoryEffectKind::BlockWrite
        };
        return arm_instruction_with_memory_effect_operand(
            address,
            if loads_program_counter {
                EffectGraphInstructionClass::Branch
            } else {
                EffectGraphInstructionClass::BlockMemory
            },
            memory_effect_kind,
            arm_block_memory_operand_shape(opcode),
            (!loads_program_counter).then_some(address + 4),
            if loads_program_counter {
                EffectGraphInstructionEdges::one(EffectGraphEdge::indirect_branch())
            } else {
                EffectGraphInstructionEdges::empty()
            },
        );
    }

    if opcode & 0x0C00_0000 == 0x0400_0000 {
        let loads_program_counter = opcode & (1 << 20) != 0 && ((opcode >> 12) & 0xF) == 15;
        let class = if loads_program_counter {
            EffectGraphInstructionClass::Branch
        } else if opcode & (1 << 20) != 0 {
            EffectGraphInstructionClass::MemoryRead
        } else {
            EffectGraphInstructionClass::MemoryWrite
        };
        return arm_instruction_with_memory_effect_operand(
            address,
            class,
            EffectGraphMemoryEffectKind::from_instruction_class(class),
            arm_single_transfer_operand_shape(opcode),
            (!loads_program_counter).then_some(address + 4),
            if loads_program_counter {
                EffectGraphInstructionEdges::one(EffectGraphEdge::indirect_branch())
            } else {
                EffectGraphInstructionEdges::empty()
            },
        );
    }

    if arm_halfword_signed_transfer_opcode_is_memory_effect(opcode) {
        let loads_program_counter = opcode & (1 << 20) != 0 && ((opcode >> 12) & 0xF) == 15;
        let class = if loads_program_counter {
            EffectGraphInstructionClass::Branch
        } else if opcode & (1 << 20) != 0 {
            EffectGraphInstructionClass::MemoryRead
        } else {
            EffectGraphInstructionClass::MemoryWrite
        };
        return arm_instruction_with_memory_effect_operand(
            address,
            class,
            EffectGraphMemoryEffectKind::from_instruction_class(class),
            arm_halfword_signed_transfer_operand_shape(opcode),
            (!loads_program_counter).then_some(address + 4),
            if loads_program_counter {
                EffectGraphInstructionEdges::one(EffectGraphEdge::indirect_branch())
            } else {
                EffectGraphInstructionEdges::empty()
            },
        );
    }

    if arm_data_processing_writes_program_counter(opcode) {
        return arm_instruction(
            address,
            EffectGraphInstructionClass::Branch,
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::indirect_branch()),
        );
    }

    arm_instruction(
        address,
        EffectGraphInstructionClass::RegisterOnly,
        fallthrough,
        EffectGraphInstructionEdges::empty(),
    )
}

pub(super) fn classify_thumb_instruction(
    address: u64,
    opcode: u16,
) -> EffectGraphInstructionFacts {
    let fallthrough = Some(address + 2);
    if opcode & 0xFF00 == 0xDF00 || opcode & 0xFF00 == 0xDE00 || opcode & 0xF800 == 0xE800 {
        return thumb_instruction(
            address,
            EffectGraphInstructionClass::System,
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::trap()),
        );
    }

    if opcode & 0xF000 == 0xD000 && opcode & 0x0F00 != 0x0F00 {
        let target_address = thumb_conditional_branch_target(address, opcode);
        return thumb_instruction(
            address,
            EffectGraphInstructionClass::Branch,
            fallthrough,
            EffectGraphInstructionEdges::two(EffectGraphEdge::conditional_branch(target_address), EffectGraphEdge::fallthrough(address + 2)),
        );
    }

    if opcode & 0xF800 == 0xE000 {
        return thumb_instruction(
            address,
            EffectGraphInstructionClass::Branch,
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::branch(thumb_unconditional_branch_target(address, opcode))),
        );
    }

    if opcode & 0xF800 == 0xF000 || opcode & 0xF800 == 0xF800 {
        return thumb_instruction(
            address,
            EffectGraphInstructionClass::Call,
            fallthrough,
            EffectGraphInstructionEdges::one(EffectGraphEdge::call(None)),
        );
    }

    if opcode & 0xFF87 == 0x4700 {
        let register_number = (opcode >> 3) & 0xF;
        let (class, edge) = if register_number == 14 {
            (EffectGraphInstructionClass::Return, EffectGraphEdge::return_edge())
        } else {
            (EffectGraphInstructionClass::Branch, EffectGraphEdge::indirect_branch())
        };
        return thumb_instruction(address, class, None, EffectGraphInstructionEdges::one(edge));
    }

    if opcode & 0xFF00 == 0xBD00 {
        return thumb_instruction_with_memory_effect_operand(
            address,
            EffectGraphInstructionClass::BlockMemory,
            EffectGraphMemoryEffectKind::BlockRead,
            thumb_block_memory_operand_shape(opcode),
            None,
            EffectGraphInstructionEdges::one(EffectGraphEdge::return_edge()),
        );
    }

    if opcode & 0xF000 == 0xC000 || opcode & 0xF600 == 0xB400 {
        return thumb_instruction_with_memory_effect_operand(
            address,
            EffectGraphInstructionClass::BlockMemory,
            thumb_block_memory_effect_kind(opcode),
            thumb_block_memory_operand_shape(opcode),
            fallthrough,
            EffectGraphInstructionEdges::empty(),
        );
    }

    if opcode & 0xF800 == 0x4800
        || opcode & 0xF200 == 0x5000
        || opcode & 0xF200 == 0x5200
        || opcode & 0xE000 == 0x6000
        || opcode & 0xF000 == 0x8000
        || opcode & 0xF000 == 0x9000
    {
        let class = if thumb_load_store_is_load(opcode) {
            EffectGraphInstructionClass::MemoryRead
        } else {
            EffectGraphInstructionClass::MemoryWrite
        };
        return thumb_instruction_with_memory_effect_operand(
            address,
            class,
            EffectGraphMemoryEffectKind::from_instruction_class(class),
            thumb_load_store_operand_shape(opcode),
            fallthrough,
            EffectGraphInstructionEdges::empty(),
        );
    }

    thumb_instruction(
        address,
        EffectGraphInstructionClass::RegisterOnly,
        fallthrough,
        EffectGraphInstructionEdges::empty(),
    )
}

pub(super) fn classify_thumb_instruction_from_bytes(
    address: u64,
    bytes: &[u8],
) -> EffectGraphInstructionFacts {
    classify_thumb_instruction(address, u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn arm_instruction(
    address: u64,
    class: EffectGraphInstructionClass,
    fallthrough: Option<u64>,
    edges: EffectGraphInstructionEdges,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_edges(address, 4, EffectInstructionSet::ARM7TDMI_ARM, class, fallthrough, edges)
}

fn arm_instruction_with_memory_effect_operand(
    address: u64,
    class: EffectGraphInstructionClass,
    memory_effect_kind: EffectGraphMemoryEffectKind,
    memory_operand_shape: EffectGraphMemoryOperandShape,
    fallthrough: Option<u64>,
    edges: EffectGraphInstructionEdges,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
        address,
        4,
        EffectInstructionSet::ARM7TDMI_ARM,
        class,
        memory_effect_kind,
        memory_operand_shape,
        fallthrough,
        edges,
    )
}

fn thumb_instruction(
    address: u64,
    class: EffectGraphInstructionClass,
    fallthrough: Option<u64>,
    edges: EffectGraphInstructionEdges,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_edges(address, 2, EffectInstructionSet::ARM7TDMI_THUMB, class, fallthrough, edges)
}

fn thumb_instruction_with_memory_effect_operand(
    address: u64,
    class: EffectGraphInstructionClass,
    memory_effect_kind: EffectGraphMemoryEffectKind,
    memory_operand_shape: EffectGraphMemoryOperandShape,
    fallthrough: Option<u64>,
    edges: EffectGraphInstructionEdges,
) -> EffectGraphInstructionFacts {
    EffectGraphInstructionFacts::new_with_memory_effect_operand_and_edges(
        address,
        2,
        EffectInstructionSet::ARM7TDMI_THUMB,
        class,
        memory_effect_kind,
        memory_operand_shape,
        fallthrough,
        edges,
    )
}

fn arm_branch_target(
    address: u64,
    opcode: u32,
) -> u64 {
    let signed_offset = ((opcode & 0x00FF_FFFF) as i32) << 8 >> 6;
    address
        .wrapping_add(8)
        .wrapping_add(signed_offset as i64 as u64)
}

pub(super) fn thumb_conditional_branch_target(
    address: u64,
    opcode: u16,
) -> u64 {
    let signed_offset = ((opcode & 0x00FF) as i8 as i16 as i64) << 1;
    address.wrapping_add(4).wrapping_add(signed_offset as u64)
}

fn thumb_unconditional_branch_target(
    address: u64,
    opcode: u16,
) -> u64 {
    let signed_offset = ((opcode & 0x07FF) as i16) << 5 >> 4;
    address
        .wrapping_add(4)
        .wrapping_add(signed_offset as i64 as u64)
}

fn arm_data_processing_writes_program_counter(opcode: u32) -> bool {
    let is_data_processing = opcode & 0x0C00_0000 == 0;
    is_data_processing && ((opcode >> 12) & 0xF) == 15
}

fn thumb_load_store_is_load(opcode: u16) -> bool {
    if opcode & 0xF800 == 0x4800 {
        return true;
    }
    if opcode & 0xF000 == 0x9000 {
        return opcode & 0x0800 != 0;
    }
    opcode & 0x0800 != 0
}

fn arm_single_transfer_operand_shape(opcode: u32) -> EffectGraphMemoryOperandShape {
    let base_register_index = ((opcode >> 16) & 0xF) as u8;
    let data_register_index = ((opcode >> 12) & 0xF) as u8;
    let access_byte_width = if opcode & (1 << 22) != 0 { 1 } else { 4 };
    if opcode & (1 << 25) == 0 {
        EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, opcode & 0x0FFF)
    } else {
        EffectGraphMemoryOperandShape::register_offset(base_register_index, data_register_index, (opcode & 0xF) as u8, access_byte_width)
    }
}

fn arm_halfword_signed_transfer_opcode_is_memory_effect(opcode: u32) -> bool {
    if opcode & 0x0E00_0090 != 0x0000_0090 {
        return false;
    }
    let transfer_opcode_bits = (opcode >> 5) & 0x3;
    let load = opcode & (1 << 20) != 0;
    matches!((load, transfer_opcode_bits), (false, 0b01) | (true, 0b01 | 0b10 | 0b11))
}

fn arm_halfword_signed_transfer_operand_shape(opcode: u32) -> EffectGraphMemoryOperandShape {
    let base_register_index = ((opcode >> 16) & 0xF) as u8;
    let data_register_index = ((opcode >> 12) & 0xF) as u8;
    let transfer_opcode_bits = (opcode >> 5) & 0x3;
    let access_byte_width = if transfer_opcode_bits == 0b10 { 1 } else { 2 };
    if opcode & (1 << 22) != 0 {
        let immediate_offset = ((opcode & 0x0000_0F00) >> 4) | (opcode & 0x0000_000F);
        EffectGraphMemoryOperandShape::with_immediate_offset(base_register_index, data_register_index, access_byte_width, immediate_offset)
    } else {
        EffectGraphMemoryOperandShape::register_offset(base_register_index, data_register_index, (opcode & 0xF) as u8, access_byte_width)
    }
}

fn arm_block_memory_operand_shape(opcode: u32) -> EffectGraphMemoryOperandShape {
    let register_list = (opcode & 0xFFFF) as u16;
    let load = opcode & (1 << 20) != 0;
    let base_register_index = ((opcode >> 16) & 0xF) as u8;
    let increment_address = opcode & (1 << 23) != 0;
    let pre_index = opcode & (1 << 24) != 0;
    let mut writeback = opcode & (1 << 21) != 0;
    if load && register_list & (1u16 << base_register_index) != 0 {
        writeback = false;
    }
    EffectGraphMemoryOperandShape::sequential_register_block_with_addressing(base_register_index, 4, register_list, increment_address, pre_index, writeback)
}

fn thumb_block_memory_effect_kind(opcode: u16) -> EffectGraphMemoryEffectKind {
    if opcode & 0x0800 != 0 {
        EffectGraphMemoryEffectKind::BlockRead
    } else {
        EffectGraphMemoryEffectKind::BlockWrite
    }
}

fn thumb_block_memory_operand_shape(opcode: u16) -> EffectGraphMemoryOperandShape {
    let load = opcode & 0x0800 != 0;
    let is_multiple_transfer = opcode & 0xF000 == 0xC000;
    let base_register_index = if is_multiple_transfer { ((opcode >> 8) & 0x7) as u8 } else { 13 };
    let register_list = thumb_block_memory_register_list(opcode);
    let increment_address = is_multiple_transfer || load;
    let pre_index = !is_multiple_transfer && !load;
    let mut writeback = true;
    if is_multiple_transfer && load && register_list & (1u16 << base_register_index) != 0 {
        writeback = false;
    }
    EffectGraphMemoryOperandShape::sequential_register_block_with_addressing(base_register_index, 4, register_list, increment_address, pre_index, writeback)
}

fn thumb_block_memory_register_list(opcode: u16) -> u16 {
    let mut register_list = opcode & 0x00FF;
    if opcode & 0xF000 != 0xC000 && opcode & 0x0100 != 0 {
        register_list |= if opcode & 0x0800 != 0 { 1 << 15 } else { 1 << 14 };
    }
    register_list
}

fn thumb_load_store_operand_shape(opcode: u16) -> EffectGraphMemoryOperandShape {
    if opcode & 0xF800 == 0x4800 {
        return EffectGraphMemoryOperandShape::with_immediate_offset(15, ((opcode >> 8) & 0x7) as u8, 4, u32::from(opcode & 0x00FF) << 2);
    }
    if opcode & 0xF200 == 0x5000 || opcode & 0xF200 == 0x5200 {
        return EffectGraphMemoryOperandShape::register_offset(
            ((opcode >> 3) & 0x7) as u8,
            (opcode & 0x7) as u8,
            ((opcode >> 6) & 0x7) as u8,
            thumb_register_offset_access_byte_width(opcode),
        );
    }
    if opcode & 0xF000 == 0x9000 {
        return EffectGraphMemoryOperandShape::with_immediate_offset(13, ((opcode >> 8) & 0x7) as u8, 4, u32::from(opcode & 0x00FF) << 2);
    }
    if opcode & 0xF000 == 0x8000 {
        return EffectGraphMemoryOperandShape::with_immediate_offset(
            ((opcode >> 3) & 0x7) as u8,
            (opcode & 0x7) as u8,
            2,
            u32::from((opcode >> 6) & 0x001F) << 1,
        );
    }
    if opcode & 0xE000 == 0x6000 {
        let access_byte_width = if opcode & 0x1000 != 0 { 1 } else { 4 };
        let immediate_scale = if access_byte_width == 4 { 2 } else { 0 };
        return EffectGraphMemoryOperandShape::with_immediate_offset(
            ((opcode >> 3) & 0x7) as u8,
            (opcode & 0x7) as u8,
            access_byte_width,
            u32::from((opcode >> 6) & 0x001F) << immediate_scale,
        );
    }
    EffectGraphMemoryOperandShape::none()
}

fn thumb_register_offset_access_byte_width(opcode: u16) -> u8 {
    if opcode & 0xF200 == 0x5200 {
        if opcode & 0x0200 != 0 { 2 } else { 1 }
    } else if opcode & 0x1000 != 0 {
        1
    } else {
        4
    }
}
