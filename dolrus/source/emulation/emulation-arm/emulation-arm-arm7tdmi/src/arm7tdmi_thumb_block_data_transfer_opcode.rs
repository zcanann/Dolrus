use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX};

const THUMB_BLOCK_DATA_TRANSFER_CLASS_MASK: u16 = 0xF000;
const THUMB_BLOCK_DATA_TRANSFER_CLASS_BITS: u16 = 0xC000;
const THUMB_PUSH_POP_CLASS_MASK: u16 = 0xF600;
const THUMB_PUSH_POP_CLASS_BITS: u16 = 0xB400;
const THUMB_LOAD_BIT: u16 = 1 << 11;
const THUMB_EXTRA_REGISTER_BIT: u16 = 1 << 8;
const THUMB_BASE_REGISTER_MASK: u16 = 0x0700;
const THUMB_REGISTER_LIST_MASK: u16 = 0x00FF;
const THUMB_BLOCK_DATA_TRANSFER_WORD_BYTES: u32 = 4;
const THUMB_BLOCK_DATA_TRANSFER_EMPTY_REGISTER_LIST_BYTES: u32 = 16 * THUMB_BLOCK_DATA_TRANSFER_WORD_BYTES;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiThumbBlockDataTransferOpcode {
    Load {
        base_register_index: usize,
        register_list: u16,
        increment_address: bool,
        pre_index: bool,
    },
    Store {
        base_register_index: usize,
        register_list: u16,
        increment_address: bool,
        pre_index: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Arm7tdmiDecodedThumbBlockDataTransferOpcode {
    opcode: Arm7tdmiThumbBlockDataTransferOpcode,
    transferred_bytes: u32,
    loads_program_counter: bool,
    load_skips_base_writeback: bool,
}

impl Arm7tdmiDecodedThumbBlockDataTransferOpcode {
    pub fn new(opcode: Arm7tdmiThumbBlockDataTransferOpcode) -> Self {
        let (load, base_register_index, register_list) = match opcode {
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                ..
            } => (true, base_register_index, register_list),
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                ..
            } => (false, base_register_index, register_list),
        };

        Self::from_decoded_parts(
            opcode,
            thumb_block_data_transfer_transferred_bytes(register_list),
            load && (register_list == 0 || register_list & (1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0),
            load && register_list & (1 << base_register_index) != 0,
        )
    }

    pub const fn from_decoded_parts(
        opcode: Arm7tdmiThumbBlockDataTransferOpcode,
        transferred_bytes: u32,
        loads_program_counter: bool,
        load_skips_base_writeback: bool,
    ) -> Self {
        Self {
            opcode,
            transferred_bytes,
            loads_program_counter,
            load_skips_base_writeback,
        }
    }

    pub const fn opcode(self) -> Arm7tdmiThumbBlockDataTransferOpcode {
        self.opcode
    }

    pub const fn transferred_bytes(self) -> u32 {
        self.transferred_bytes
    }

    pub const fn loads_program_counter(self) -> bool {
        self.loads_program_counter
    }

    pub const fn load_skips_base_writeback(self) -> bool {
        self.load_skips_base_writeback
    }
}

pub fn decode_arm7tdmi_thumb_block_data_transfer_opcode(opcode: u16) -> Option<Arm7tdmiThumbBlockDataTransferOpcode> {
    if opcode & THUMB_BLOCK_DATA_TRANSFER_CLASS_MASK == THUMB_BLOCK_DATA_TRANSFER_CLASS_BITS {
        let base_register_index = usize::from((opcode & THUMB_BASE_REGISTER_MASK) >> 8);
        let register_list = opcode & THUMB_REGISTER_LIST_MASK;
        let load = opcode & THUMB_LOAD_BIT != 0;

        return Some(if load {
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                increment_address: true,
                pre_index: false,
            }
        } else {
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                increment_address: true,
                pre_index: false,
            }
        });
    }

    if opcode & THUMB_PUSH_POP_CLASS_MASK == THUMB_PUSH_POP_CLASS_BITS {
        let load = opcode & THUMB_LOAD_BIT != 0;
        let extra_register_index = if load { ARM_PROGRAM_COUNTER_REGISTER_INDEX } else { ARM_LINK_REGISTER_INDEX };
        let register_list = resolve_thumb_push_pop_register_list(opcode, extra_register_index);

        return Some(if load {
            Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                register_list,
                increment_address: true,
                pre_index: false,
            }
        } else {
            Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                register_list,
                increment_address: false,
                pre_index: true,
            }
        });
    }

    None
}

fn resolve_thumb_push_pop_register_list(
    opcode: u16,
    extra_register_index: usize,
) -> u16 {
    let mut register_list = opcode & THUMB_REGISTER_LIST_MASK;
    if opcode & THUMB_EXTRA_REGISTER_BIT != 0 {
        register_list |= 1 << extra_register_index;
    }

    register_list
}

fn thumb_block_data_transfer_transferred_bytes(register_list: u16) -> u32 {
    if register_list == 0 {
        THUMB_BLOCK_DATA_TRANSFER_EMPTY_REGISTER_LIST_BYTES
    } else {
        register_list.count_ones() * THUMB_BLOCK_DATA_TRANSFER_WORD_BYTES
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX};

    use super::{Arm7tdmiDecodedThumbBlockDataTransferOpcode, Arm7tdmiThumbBlockDataTransferOpcode, decode_arm7tdmi_thumb_block_data_transfer_opcode};

    #[test]
    fn decodes_thumb_multiple_transfer_and_stack_transfer_opcodes() {
        assert_eq!(
            decode_arm7tdmi_thumb_block_data_transfer_opcode(0xC803),
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index: 0,
                register_list: 0x0003,
                increment_address: true,
                pre_index: false,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_block_data_transfer_opcode(0xC306),
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index: 3,
                register_list: 0x0006,
                increment_address: true,
                pre_index: false,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_block_data_transfer_opcode(0xB530),
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                register_list: (1 << ARM_LINK_REGISTER_INDEX) | 0x0030,
                increment_address: false,
                pre_index: true,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_block_data_transfer_opcode(0xBD01),
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                register_list: (1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) | 0x0001,
                increment_address: true,
                pre_index: false,
            })
        );
    }

    #[test]
    fn accepts_empty_register_lists_and_rejects_other_thumb_opcode_classes() {
        assert_eq!(
            decode_arm7tdmi_thumb_block_data_transfer_opcode(0xC800),
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Load {
                base_register_index: 0,
                register_list: 0,
                increment_address: true,
                pre_index: false,
            })
        );
        assert_eq!(
            decode_arm7tdmi_thumb_block_data_transfer_opcode(0xB400),
            Some(Arm7tdmiThumbBlockDataTransferOpcode::Store {
                base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
                register_list: 0,
                increment_address: false,
                pre_index: true,
            })
        );
        assert_eq!(decode_arm7tdmi_thumb_block_data_transfer_opcode(0x4902), None);
        assert_eq!(decode_arm7tdmi_thumb_block_data_transfer_opcode(0xA800), None);
    }

    #[test]
    fn decoded_thumb_block_data_transfer_opcode_caches_shape_facts() {
        let decoded_push = Arm7tdmiDecodedThumbBlockDataTransferOpcode::new(Arm7tdmiThumbBlockDataTransferOpcode::Store {
            base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
            register_list: (1 << ARM_LINK_REGISTER_INDEX) | 0x0030,
            increment_address: false,
            pre_index: true,
        });

        assert_eq!(decoded_push.transferred_bytes(), 12);
        assert!(!decoded_push.loads_program_counter());
        assert!(!decoded_push.load_skips_base_writeback());

        let decoded_empty_pop = Arm7tdmiDecodedThumbBlockDataTransferOpcode::new(Arm7tdmiThumbBlockDataTransferOpcode::Load {
            base_register_index: ARM_STACK_POINTER_REGISTER_INDEX,
            register_list: 0,
            increment_address: true,
            pre_index: false,
        });

        assert_eq!(decoded_empty_pop.transferred_bytes(), 64);
        assert!(decoded_empty_pop.loads_program_counter());
        assert!(!decoded_empty_pop.load_skips_base_writeback());

        let decoded_load_with_base = Arm7tdmiDecodedThumbBlockDataTransferOpcode::new(Arm7tdmiThumbBlockDataTransferOpcode::Load {
            base_register_index: 0,
            register_list: 0x0003,
            increment_address: true,
            pre_index: false,
        });

        assert_eq!(decoded_load_with_base.transferred_bytes(), 8);
        assert!(!decoded_load_with_base.loads_program_counter());
        assert!(decoded_load_with_base.load_skips_base_writeback());
    }
}
