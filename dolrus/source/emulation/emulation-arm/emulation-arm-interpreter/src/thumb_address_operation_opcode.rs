use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX};

const THUMB_ADDRESS_REGISTER_CLASS_MASK: u16 = 0xF000;
const THUMB_ADDRESS_REGISTER_CLASS_BITS: u16 = 0xA000;
const THUMB_STACK_POINTER_ADJUST_CLASS_MASK: u16 = 0xFF00;
const THUMB_STACK_POINTER_ADJUST_CLASS_BITS: u16 = 0xB000;
const THUMB_ADDRESS_BASE_STACK_POINTER_BIT: u16 = 1 << 11;
const THUMB_STACK_POINTER_ADJUST_SUBTRACT_BIT: u16 = 1 << 7;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ThumbAddressOperationOpcode {
    AddToRegister {
        destination_register_index: usize,
        base_register_index: usize,
        immediate_offset: u32,
    },
    AdjustStackPointer {
        subtract: bool,
        immediate_offset: u32,
    },
}

pub(crate) fn decode_thumb_address_operation_opcode(opcode: u16) -> Option<ThumbAddressOperationOpcode> {
    if opcode & THUMB_ADDRESS_REGISTER_CLASS_MASK == THUMB_ADDRESS_REGISTER_CLASS_BITS {
        let base_register_index = if opcode & THUMB_ADDRESS_BASE_STACK_POINTER_BIT != 0 {
            ARM_STACK_POINTER_REGISTER_INDEX
        } else {
            ARM_PROGRAM_COUNTER_REGISTER_INDEX
        };

        return Some(ThumbAddressOperationOpcode::AddToRegister {
            destination_register_index: usize::from((opcode >> 8) & 0x0007),
            base_register_index,
            immediate_offset: u32::from(opcode & 0x00FF) << 2,
        });
    }

    if opcode & THUMB_STACK_POINTER_ADJUST_CLASS_MASK == THUMB_STACK_POINTER_ADJUST_CLASS_BITS {
        return Some(ThumbAddressOperationOpcode::AdjustStackPointer {
            subtract: opcode & THUMB_STACK_POINTER_ADJUST_SUBTRACT_BIT != 0,
            immediate_offset: u32::from(opcode & 0x007F) << 2,
        });
    }

    None
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX};

    use super::{ThumbAddressOperationOpcode, decode_thumb_address_operation_opcode};

    #[test]
    fn decodes_program_counter_relative_stack_pointer_relative_and_stack_pointer_adjust_opcodes() {
        assert_eq!(
            decode_thumb_address_operation_opcode(0xA102),
            Some(ThumbAddressOperationOpcode::AddToRegister {
                destination_register_index: 1,
                base_register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
                immediate_offset: 8,
            })
        );
        assert_eq!(
            decode_thumb_address_operation_opcode(0xA902),
            Some(ThumbAddressOperationOpcode::AddToRegister {
                destination_register_index: 1,
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                immediate_offset: 8,
            })
        );
        assert_eq!(
            decode_thumb_address_operation_opcode(0xB003),
            Some(ThumbAddressOperationOpcode::AdjustStackPointer {
                subtract: false,
                immediate_offset: 12,
            })
        );
        assert_eq!(
            decode_thumb_address_operation_opcode(0xB082),
            Some(ThumbAddressOperationOpcode::AdjustStackPointer {
                subtract: true,
                immediate_offset: 8,
            })
        );
    }

    #[test]
    fn ignores_non_matching_thumb_address_operation_opcodes() {
        assert_eq!(decode_thumb_address_operation_opcode(0x4800), None);
        assert_eq!(decode_thumb_address_operation_opcode(0xB400), None);
    }
}
