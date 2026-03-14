const THUMB_LITERAL_LOAD_CLASS_MASK: u16 = 0xF800;
const THUMB_LITERAL_LOAD_CLASS_BITS: u16 = 0x4800;
const THUMB_REGISTER_OFFSET_LOAD_STORE_CLASS_MASK: u16 = 0xF200;
const THUMB_REGISTER_OFFSET_WORD_BYTE_CLASS_BITS: u16 = 0x5000;
const THUMB_REGISTER_OFFSET_HALFWORD_SIGNED_CLASS_BITS: u16 = 0x5200;
const THUMB_REGISTER_OFFSET_LOAD_BIT: u16 = 1 << 11;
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
        operation: Arm7tdmiThumbRegisterOffsetLoadStoreOperation,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Arm7tdmiThumbRegisterOffsetLoadStoreOperation {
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

    None
}

fn decode_thumb_word_byte_register_offset_operation(opcode: u16) -> Arm7tdmiThumbRegisterOffsetLoadStoreOperation {
    let load = opcode & THUMB_REGISTER_OFFSET_LOAD_BIT != 0;
    let byte_access = opcode & THUMB_REGISTER_OFFSET_TYPE_BIT != 0;

    match (load, byte_access) {
        (false, false) => Arm7tdmiThumbRegisterOffsetLoadStoreOperation::StoreWord,
        (false, true) => Arm7tdmiThumbRegisterOffsetLoadStoreOperation::StoreByte,
        (true, false) => Arm7tdmiThumbRegisterOffsetLoadStoreOperation::LoadWord,
        (true, true) => Arm7tdmiThumbRegisterOffsetLoadStoreOperation::LoadByte,
    }
}

fn decode_thumb_halfword_signed_register_offset_operation(opcode: u16) -> Arm7tdmiThumbRegisterOffsetLoadStoreOperation {
    let halfword_load = opcode & THUMB_REGISTER_OFFSET_LOAD_BIT != 0;
    let signed_load = opcode & THUMB_REGISTER_OFFSET_TYPE_BIT != 0;

    match (halfword_load, signed_load) {
        (false, false) => Arm7tdmiThumbRegisterOffsetLoadStoreOperation::StoreHalfword,
        (false, true) => Arm7tdmiThumbRegisterOffsetLoadStoreOperation::LoadSignedByte,
        (true, false) => Arm7tdmiThumbRegisterOffsetLoadStoreOperation::LoadHalfword,
        (true, true) => Arm7tdmiThumbRegisterOffsetLoadStoreOperation::LoadSignedHalfword,
    }
}

#[cfg(test)]
mod tests {
    use super::{Arm7tdmiThumbLoadStoreOpcode, Arm7tdmiThumbRegisterOffsetLoadStoreOperation, decode_arm7tdmi_thumb_load_store_opcode};

    #[test]
    fn decodes_thumb_literal_and_register_offset_load_store_opcodes() {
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
                operation: Arm7tdmiThumbRegisterOffsetLoadStoreOperation::LoadWord,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x54D1),
            Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                base_register_index: 2,
                offset_register_index: 3,
                data_register_index: 1,
                operation: Arm7tdmiThumbRegisterOffsetLoadStoreOperation::StoreByte,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x5AD1),
            Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                base_register_index: 2,
                offset_register_index: 3,
                data_register_index: 1,
                operation: Arm7tdmiThumbRegisterOffsetLoadStoreOperation::LoadHalfword,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_load_store_opcode(0x5ED1),
            Some(Arm7tdmiThumbLoadStoreOpcode::RegisterOffset {
                base_register_index: 2,
                offset_register_index: 3,
                data_register_index: 1,
                operation: Arm7tdmiThumbRegisterOffsetLoadStoreOperation::LoadSignedHalfword,
            })
        );
    }

    #[test]
    fn ignores_non_matching_thumb_load_store_opcodes() {
        assert_eq!(decode_arm7tdmi_thumb_load_store_opcode(0x6800), None);
        assert_eq!(decode_arm7tdmi_thumb_load_store_opcode(0x9800), None);
    }
}
