use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;

const ARM_BLOCK_DATA_TRANSFER_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_BLOCK_DATA_TRANSFER_CLASS_BITS: u32 = 0x0800_0000;
const ARM_BLOCK_DATA_TRANSFER_PRE_INDEX_BIT: u32 = 1 << 24;
const ARM_BLOCK_DATA_TRANSFER_ADD_OFFSET_BIT: u32 = 1 << 23;
const ARM_BLOCK_DATA_TRANSFER_SPECIAL_REGISTER_BANK_BIT: u32 = 1 << 22;
const ARM_BLOCK_DATA_TRANSFER_WRITEBACK_BIT: u32 = 1 << 21;
const ARM_BLOCK_DATA_TRANSFER_LOAD_BIT: u32 = 1 << 20;
const ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_MASK: u32 = 0x000F_0000;
const ARM_BLOCK_DATA_TRANSFER_REGISTER_LIST_MASK: u32 = 0x0000_FFFF;
const ARM_BLOCK_DATA_TRANSFER_WORD_BYTES: u32 = 4;
const ARM_BLOCK_DATA_TRANSFER_EMPTY_REGISTER_LIST_BYTES: u32 = 16 * ARM_BLOCK_DATA_TRANSFER_WORD_BYTES;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiArmBlockDataTransferOpcode {
    Load {
        base_register_index: usize,
        register_list: u16,
        increment_address: bool,
        pre_index: bool,
        special_register_bank: bool,
        writeback: bool,
    },
    Store {
        base_register_index: usize,
        register_list: u16,
        increment_address: bool,
        pre_index: bool,
        special_register_bank: bool,
        writeback: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Arm7tdmiDecodedArmBlockDataTransferOpcode {
    opcode: Arm7tdmiArmBlockDataTransferOpcode,
    register_walk_plan: Arm7tdmiArmBlockDataTransferRegisterWalkPlan,
    transferred_bytes: u32,
    loads_program_counter: bool,
    load_skips_base_writeback: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Arm7tdmiArmBlockDataTransferRegisterWalkPlan {
    packed_register_indices: u64,
    register_count: u8,
}

impl Arm7tdmiArmBlockDataTransferRegisterWalkPlan {
    pub fn new(register_list: u16) -> Self {
        if register_list == 0 {
            return Self::from_single_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX);
        }

        let mut packed_register_indices = 0u64;
        let mut register_count = 0u8;
        let mut remaining_registers = register_list;
        while remaining_registers != 0 {
            let register_index = remaining_registers.trailing_zeros();
            packed_register_indices |= u64::from(register_index) << (u32::from(register_count) * 4);
            register_count += 1;
            remaining_registers &= remaining_registers - 1;
        }

        Self {
            packed_register_indices,
            register_count,
        }
    }

    pub const fn from_parts(
        packed_register_indices: u64,
        register_count: u8,
    ) -> Self {
        Self {
            packed_register_indices,
            register_count,
        }
    }

    const fn from_single_register(register_index: usize) -> Self {
        Self {
            packed_register_indices: register_index as u64,
            register_count: 1,
        }
    }

    pub const fn packed_register_indices(self) -> u64 {
        self.packed_register_indices
    }

    pub const fn register_count(self) -> u8 {
        self.register_count
    }

    pub const fn register_index_at(
        self,
        transfer_index: u8,
    ) -> usize {
        ((self.packed_register_indices >> ((transfer_index as u32) * 4)) & 0x0F) as usize
    }

    pub const fn first_register_index(self) -> usize {
        self.register_index_at(0)
    }

    pub const fn last_register_index(self) -> usize {
        self.register_index_at(self.register_count.saturating_sub(1))
    }
}

impl Arm7tdmiDecodedArmBlockDataTransferOpcode {
    pub fn new(opcode: Arm7tdmiArmBlockDataTransferOpcode) -> Self {
        let (load, base_register_index, register_list) = match opcode {
            Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index,
                register_list,
                ..
            } => (true, base_register_index, register_list),
            Arm7tdmiArmBlockDataTransferOpcode::Store {
                base_register_index,
                register_list,
                ..
            } => (false, base_register_index, register_list),
        };

        Self::from_decoded_parts(
            opcode,
            Arm7tdmiArmBlockDataTransferRegisterWalkPlan::new(register_list),
            arm_block_data_transfer_transferred_bytes(register_list),
            load && (register_list == 0 || register_list & (1 << ARM_PROGRAM_COUNTER_REGISTER_INDEX) != 0),
            load && register_list & (1 << base_register_index) != 0,
        )
    }

    pub const fn from_decoded_parts(
        opcode: Arm7tdmiArmBlockDataTransferOpcode,
        register_walk_plan: Arm7tdmiArmBlockDataTransferRegisterWalkPlan,
        transferred_bytes: u32,
        loads_program_counter: bool,
        load_skips_base_writeback: bool,
    ) -> Self {
        Self {
            opcode,
            register_walk_plan,
            transferred_bytes,
            loads_program_counter,
            load_skips_base_writeback,
        }
    }

    pub const fn opcode(self) -> Arm7tdmiArmBlockDataTransferOpcode {
        self.opcode
    }

    pub const fn register_walk_plan(self) -> Arm7tdmiArmBlockDataTransferRegisterWalkPlan {
        self.register_walk_plan
    }

    pub const fn transferred_bytes(self) -> u32 {
        self.transferred_bytes
    }

    pub const fn transferred_word_count(self) -> u8 {
        (self.transferred_bytes / ARM_BLOCK_DATA_TRANSFER_WORD_BYTES) as u8
    }

    pub const fn loads_program_counter(self) -> bool {
        self.loads_program_counter
    }

    pub const fn load_skips_base_writeback(self) -> bool {
        self.load_skips_base_writeback
    }
}

pub fn decode_arm7tdmi_arm_block_data_transfer_opcode(opcode: u32) -> Option<Arm7tdmiArmBlockDataTransferOpcode> {
    if opcode & ARM_BLOCK_DATA_TRANSFER_CLASS_MASK != ARM_BLOCK_DATA_TRANSFER_CLASS_BITS {
        return None;
    }

    let base_register_index = ((opcode & ARM_BLOCK_DATA_TRANSFER_BASE_REGISTER_MASK) >> 16) as usize;
    let register_list = (opcode & ARM_BLOCK_DATA_TRANSFER_REGISTER_LIST_MASK) as u16;
    let increment_address = opcode & ARM_BLOCK_DATA_TRANSFER_ADD_OFFSET_BIT != 0;
    let pre_index = opcode & ARM_BLOCK_DATA_TRANSFER_PRE_INDEX_BIT != 0;
    let special_register_bank = opcode & ARM_BLOCK_DATA_TRANSFER_SPECIAL_REGISTER_BANK_BIT != 0;
    let writeback = opcode & ARM_BLOCK_DATA_TRANSFER_WRITEBACK_BIT != 0;
    let load = opcode & ARM_BLOCK_DATA_TRANSFER_LOAD_BIT != 0;

    if load {
        Some(Arm7tdmiArmBlockDataTransferOpcode::Load {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank,
            writeback,
        })
    } else {
        Some(Arm7tdmiArmBlockDataTransferOpcode::Store {
            base_register_index,
            register_list,
            increment_address,
            pre_index,
            special_register_bank,
            writeback,
        })
    }
}

fn arm_block_data_transfer_transferred_bytes(register_list: u16) -> u32 {
    if register_list == 0 {
        ARM_BLOCK_DATA_TRANSFER_EMPTY_REGISTER_LIST_BYTES
    } else {
        register_list.count_ones() * ARM_BLOCK_DATA_TRANSFER_WORD_BYTES
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ARM_PROGRAM_COUNTER_REGISTER_INDEX;

    use super::{
        Arm7tdmiArmBlockDataTransferOpcode, Arm7tdmiArmBlockDataTransferRegisterWalkPlan, Arm7tdmiDecodedArmBlockDataTransferOpcode,
        decode_arm7tdmi_arm_block_data_transfer_opcode,
    };

    #[test]
    fn decodes_load_and_store_block_data_transfer_opcodes() {
        assert_eq!(
            decode_arm7tdmi_arm_block_data_transfer_opcode(0xE8B0_000E),
            Some(Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index: 0,
                register_list: 0x000E,
                increment_address: true,
                pre_index: false,
                special_register_bank: false,
                writeback: true,
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_block_data_transfer_opcode(0xE92D_4030),
            Some(Arm7tdmiArmBlockDataTransferOpcode::Store {
                base_register_index: 13,
                register_list: 0x4030,
                increment_address: false,
                pre_index: true,
                special_register_bank: false,
                writeback: true,
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_block_data_transfer_opcode(0xE8FD_0001),
            Some(Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index: 13,
                register_list: 0x0001,
                increment_address: true,
                pre_index: false,
                special_register_bank: true,
                writeback: true,
            })
        );
        assert_eq!(
            decode_arm7tdmi_arm_block_data_transfer_opcode(0xE9C0_4000),
            Some(Arm7tdmiArmBlockDataTransferOpcode::Store {
                base_register_index: 0,
                register_list: 0x4000,
                increment_address: true,
                pre_index: true,
                special_register_bank: true,
                writeback: false,
            })
        );
    }

    #[test]
    fn accepts_empty_register_lists_and_rejects_other_opcode_classes() {
        assert_eq!(
            decode_arm7tdmi_arm_block_data_transfer_opcode(0xE8B0_0000),
            Some(Arm7tdmiArmBlockDataTransferOpcode::Load {
                base_register_index: 0,
                register_list: 0,
                increment_address: true,
                pre_index: false,
                special_register_bank: false,
                writeback: true,
            })
        );
        assert_eq!(decode_arm7tdmi_arm_block_data_transfer_opcode(0xE590_1000), None);
        assert_eq!(decode_arm7tdmi_arm_block_data_transfer_opcode(0xEA00_0001), None);
    }

    #[test]
    fn decoded_arm_block_data_transfer_opcode_caches_shape_facts() {
        let decoded_load = Arm7tdmiDecodedArmBlockDataTransferOpcode::new(Arm7tdmiArmBlockDataTransferOpcode::Load {
            base_register_index: 0,
            register_list: 0x8003,
            increment_address: true,
            pre_index: false,
            special_register_bank: false,
            writeback: true,
        });

        assert_eq!(decoded_load.transferred_bytes(), 12);
        assert_eq!(decoded_load.transferred_word_count(), 3);
        assert_eq!(
            decoded_load.register_walk_plan(),
            Arm7tdmiArmBlockDataTransferRegisterWalkPlan::from_parts(0xF10, 3)
        );
        assert_eq!(decoded_load.register_walk_plan().first_register_index(), 0);
        assert_eq!(decoded_load.register_walk_plan().last_register_index(), ARM_PROGRAM_COUNTER_REGISTER_INDEX);
        assert!(decoded_load.loads_program_counter());
        assert!(decoded_load.load_skips_base_writeback());

        let decoded_empty_store = Arm7tdmiDecodedArmBlockDataTransferOpcode::new(Arm7tdmiArmBlockDataTransferOpcode::Store {
            base_register_index: 13,
            register_list: 0,
            increment_address: false,
            pre_index: true,
            special_register_bank: false,
            writeback: true,
        });

        assert_eq!(decoded_empty_store.transferred_bytes(), 64);
        assert_eq!(
            decoded_empty_store.register_walk_plan(),
            Arm7tdmiArmBlockDataTransferRegisterWalkPlan::from_parts(0xF, 1)
        );
        assert_eq!(
            decoded_empty_store.register_walk_plan().first_register_index(),
            ARM_PROGRAM_COUNTER_REGISTER_INDEX
        );
        assert_eq!(
            decoded_empty_store.register_walk_plan().last_register_index(),
            ARM_PROGRAM_COUNTER_REGISTER_INDEX
        );
        assert!(!decoded_empty_store.loads_program_counter());
        assert!(!decoded_empty_store.load_skips_base_writeback());
    }
}
