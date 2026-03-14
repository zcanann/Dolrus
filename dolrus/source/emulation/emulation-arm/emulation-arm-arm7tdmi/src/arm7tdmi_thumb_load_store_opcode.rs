use emulation_arm_core::ARM_STACK_POINTER_REGISTER_INDEX;

const THUMB_LITERAL_LOAD_CLASS_MASK: u16 = 0xF800;
const THUMB_LITERAL_LOAD_CLASS_BITS: u16 = 0x4800;
const THUMB_REGISTER_OFFSET_LOAD_STORE_CLASS_MASK: u16 = 0xF200;
const THUMB_REGISTER_OFFSET_WORD_BYTE_CLASS_BITS: u16 = 0x5000;
const THUMB_REGISTER_OFFSET_HALFWORD_SIGNED_CLASS_BITS: u16 = 0x5200;
const THUMB_IMMEDIATE_OFFSET_WORD_BYTE_CLASS_MASK: u16 = 0xE000;
const THUMB_IMMEDIATE_OFFSET_WORD_BYTE_CLASS_BITS: u16 = 0x6000;
const THUMB_IMMEDIATE_OFFSET_HALFWORD_CLASS_MASK: u16 = 0xF000;
const THUMB_IMMEDIATE_OFFSET_HALFWORD_CLASS_BITS: u16 = 0x8000;
const THUMB_STACK_POINTER_RELATIVE_CLASS_MASK: u16 = 0xF000;
const THUMB_STACK_POINTER_RELATIVE_CLASS_BITS: u16 = 0x9000;
const THUMB_LOAD_BIT: u16 = 1 << 11;
const THUMB_IMMEDIATE_OFFSET_BYTE_ACCESS_BIT: u16 = 1 << 12;
const THUMB_REGISTER_OFFSET_TYPE_BIT: u16 = 1 << 10;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Arm7tdmiThumbLoadStoreOpcode {
    LiteralLoad {
        destination_register_index: usize,
        immediate_offset: u32,
    },
    RegisterOffset {
        base_register_index: usize,
        offset_register_index: usize,
        data_register_index: usize,
        operation: Arm7tdmiThumbLoadStoreOperation,
    },
    ImmediateOffset {
        base_register_index: usize,
        data_register_index: usize,
        immediate_offset: u32,
        operation: Arm7tdmiThumbLoadStoreOperation,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Arm7tdmiThumbLoadStoreOperation {
    StoreWord,
    StoreByte,
    StoreHalfword,
    LoadWord,
    LoadByte,
    LoadHalfword,
    LoadSignedByte,
    LoadSignedHalfword,
}

pub(crate) fn decode_arm7tdmi_thumb_load_store_opcode(opcode: u16) -> Option<Arm7tdmiThumbLoadStoreOpcode> {
    if opcode & THUMB_LITERAL_LOAD_CLASS_MASK == THUMB_LITERAL_LOAD_CLASS_BITS {
        return Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad {
            destination_register_index: usize::from((opcode >> 8) & 0x0007),
            immediate_offset: u32::from(opcode & 0x00FF) << 2,
        });
    }

    if opcode & THUMB_REGISTER_OFFSET_LOAD_STORE_CLASS_MASK == THUMB_REGISTER_OFFSET_WORD_BYTE_CLASS_BITS {
        return Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            base_register_index: usize::from((opcode >> 3) & 0x0007),
            offset_register_index: usize::from((opcode >> 6) & 0x0007),
            data_register_index: usize::from(opcode & 0x0007),
            operation: decode_thumb_word_byte_register_offset_operation(opcode),
        });
    }

    if opcode & THUMB_REGISTER_OFFSET_LOAD_STORE_CLASS_MASK == THUMB_REGISTER_OFFSET_HALFWORD_SIGNED_CLASS_BITS {
        return Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
            base_register_index: usize::from((opcode >> 3) & 0x0007),
            offset_register_index: usize::from((opcode >> 6) & 0x0007),
            data_register_index: usize::from(opcode & 0x0007),
            operation: decode_thumb_halfword_signed_register_offset_operation(opcode),
        });
    }

    if opcode & THUMB_IMMEDIATE_OFFSET_WORD_BYTE_CLASS_MASK == THUMB_IMMEDIATE_OFFSET_WORD_BYTE_CLASS_BITS {
        return Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index: usize::from((opcode >> 3) & 0x0007),
            data_register_index: usize::from(opcode & 0x0007),
            immediate_offset: decode_thumb_word_byte_immediate_offset(opcode),
            operation: decode_thumb_word_byte_immediate_operation(opcode),
        });
    }

    if opcode & THUMB_IMMEDIATE_OFFSET_HALFWORD_CLASS_MASK == THUMB_IMMEDIATE_OFFSET_HALFWORD_CLASS_BITS {
        return Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index: usize::from((opcode >> 3) & 0x0007),
            data_register_index: usize::from(opcode & 0x0007),
            immediate_offset: u32::from((opcode >> 6) & 0x001F) << 1,
            operation: decode_thumb_halfword_immediate_operation(opcode),
        });
    }

    if opcode & THUMB_STACK_POINTER_RELATIVE_CLASS_MASK == THUMB_STACK_POINTER_RELATIVE_CLASS_BITS {
        return Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
            base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
            data_register_index: usize::from((opcode >> 8) & 0x0007),
            immediate_offset: u32::from(opcode & 0x00FF) << 2,
            operation: decode_thumb_stack_pointer_relative_operation(opcode),
        });
    }

    None
}

fn decode_thumb_word_byte_register_offset_operation(opcode: u16) -> Arm7tdmiThumbLoadStoreOperation {
    let load = opcode & THUMB_LOAD_BIT != 0;
    let byte_access = opcode & THUMB_REGISTER_OFFSET_TYPE_BIT != 0;

    decode_thumb_word_byte_operation(load, byte_access)
}

fn decode_thumb_halfword_signed_register_offset_operation(opcode: u16) -> Arm7tdmiThumbLoadStoreOperation {
    let halfword_load = opcode & THUMB_LOAD_BIT != 0;
    let signed_load = opcode & THUMB_REGISTER_OFFSET_TYPE_BIT != 0;

    match (halfword_load, signed_load) {
        (false, false) => Arm7tdmiThumbLoadStoreOperation::StoreHalfword,
        (false, true) => Arm7tdmiThumbLoadStoreOperation::LoadSignedByte,
        (true, false) => Arm7tdmiThumbLoadStoreOperation::LoadHalfword,
        (true, true) => Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword,
    }
}

fn decode_thumb_word_byte_immediate_offset(opcode: u16) -> u32 {
    let immediate_unit_count = u32::from((opcode >> 6) & 0x001F);
    let byte_access = opcode & THUMB_IMMEDIATE_OFFSET_BYTE_ACCESS_BIT != 0;
    let access_scale_shift = if byte_access { 0 } else { 2 };

    immediate_unit_count << access_scale_shift
}

fn decode_thumb_word_byte_immediate_operation(opcode: u16) -> Arm7tdmiThumbLoadStoreOperation {
    let load = opcode & THUMB_LOAD_BIT != 0;
    let byte_access = opcode & THUMB_IMMEDIATE_OFFSET_BYTE_ACCESS_BIT != 0;

    decode_thumb_word_byte_operation(load, byte_access)
}

fn decode_thumb_word_byte_operation(
    load: bool,
    byte_access: bool,
) -> Arm7tdmiThumbLoadStoreOperation {
    match (load, byte_access) {
        (false, false) => Arm7tdmiThumbLoadStoreOperation::StoreWord,
        (false, true) => Arm7tdmiThumbLoadStoreOperation::StoreByte,
        (true, false) => Arm7tdmiThumbLoadStoreOperation::LoadWord,
        (true, true) => Arm7tdmiThumbLoadStoreOperation::LoadByte,
    }
}

fn decode_thumb_halfword_immediate_operation(opcode: u16) -> Arm7tdmiThumbLoadStoreOperation {
    if opcode & THUMB_LOAD_BIT != 0 {
        Arm7tdmiThumbLoadStoreOperation::LoadHalfword
    } else {
        Arm7tdmiThumbLoadStoreOperation::StoreHalfword
    }
}

fn decode_thumb_stack_pointer_relative_operation(opcode: u16) -> Arm7tdmiThumbLoadStoreOperation {
    if opcode & THUMB_LOAD_BIT != 0 {
        Arm7tdmiThumbLoadStoreOperation::LoadWord
    } else {
        Arm7tdmiThumbLoadStoreOperation::StoreWord
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ARM_STACK_POINTER_REGISTER_INDEX;

    use super::{Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbLoadStoreOperation, decode_arm7tdmi_thumb_load_store_opcode};

    #[test]
    fn decodes_thumb_literal_register_offset_and_immediate_load_store_opcodes() {
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x4902),
            Some(Arm7tdmiThumbLoadStoreOpcode::LiteralLoad {
                destination_register_index: 1,
                immediate_offset: 8,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x58D1),
            Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                base_register_index: 2,
                offset_register_index: 3,
                data_register_index: 1,
                operation: Arm7tdmiThumbLoadStoreOperation::LoadWord,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x54D1),
            Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                base_register_index: 2,
                offset_register_index: 3,
                data_register_index: 1,
                operation: Arm7tdmiThumbLoadStoreOperation::StoreByte,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x5AD1),
            Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                base_register_index: 2,
                offset_register_index: 3,
                data_register_index: 1,
                operation: Arm7tdmiThumbLoadStoreOperation::LoadHalfword,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x5ED1),
            Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                base_register_index: 2,
                offset_register_index: 3,
                data_register_index: 1,
                operation: Arm7tdmiThumbLoadStoreOperation::LoadSignedHalfword,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x69D1),
            Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                base_register_index: 2,
                data_register_index: 1,
                immediate_offset: 28,
                operation: Arm7tdmiThumbLoadStoreOperation::LoadWord,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x71D1),
            Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                base_register_index: 2,
                data_register_index: 1,
                immediate_offset: 7,
                operation: Arm7tdmiThumbLoadStoreOperation::StoreByte,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x89D1),
            Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                base_register_index: 2,
                data_register_index: 1,
                immediate_offset: 14,
                operation: Arm7tdmiThumbLoadStoreOperation::LoadHalfword,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x9902),
            Some(Arm7tdmiThumbLoadStoreOpcode::ImmediateOffset {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                data_register_index: 1,
                immediate_offset: 8,
                operation: Arm7tdmiThumbLoadStoreOperation::LoadWord,
            })
        );
    }

    #[test]
    fn ignores_non_matching_thumb_load_store_opcodes() {
        assert_eq!(decode_arm7tdmi_thumb_load_store_opcode(0xA800), None);
        assert_eq!(decode_arm7tdmi_thumb_load_store_opcode(0xB000), None);
    }
}
