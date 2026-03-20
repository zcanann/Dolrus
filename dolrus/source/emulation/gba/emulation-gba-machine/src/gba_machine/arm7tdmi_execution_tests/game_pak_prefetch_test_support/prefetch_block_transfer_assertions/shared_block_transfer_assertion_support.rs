use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

use super::super::super::super::GbaMachine;
use super::super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_register_expectation, assert_register_expectations,
};
use super::super::prefetch_scenarios::RegisterExpectation;

pub(super) const BASELINE_WAITCNT: u16 = 0x0414;
pub(super) const PREFETCHED_WAITCNT: u16 = 0x4414;
pub(super) const IWRAM_BASELINE_WAITCNT: u16 = 0x0404;
pub(super) const IWRAM_PREFETCHED_WAITCNT: u16 = 0x4404;

pub(super) const ARM_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
pub(super) const ARM_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
pub(super) const ARM_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0008;
pub(super) const THUMB_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
pub(super) const THUMB_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
pub(super) const THUMB_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;

pub(super) const BLOCK_TRANSFER_FIRST_WORD_ADDRESS: u32 = 0x0300_0100;
pub(super) const BLOCK_TRANSFER_SECOND_WORD_ADDRESS: u32 = 0x0300_0104;
pub(super) const BLOCK_TRANSFER_SECOND_TO_LAST_WORD_ADDRESS: u32 = 0x0300_0114;
pub(super) const BLOCK_TRANSFER_LAST_WORD_ADDRESS: u32 = 0x0300_0118;

pub(super) const SUPERVISOR_STACK_POINTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
    value: 0xAAAA_AAAD,
};
pub(super) const SUPERVISOR_LINK_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_LINK_REGISTER_INDEX,
    value: 0xBBBB_BBBE,
};
pub(super) const SYSTEM_STACK_POINTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_STACK_POINTER_REGISTER_INDEX,
    value: 0x6666_6666,
};
pub(super) const SYSTEM_LINK_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_LINK_REGISTER_INDEX,
    value: 0x7777_7777,
};

pub(super) const ARM_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
pub(super) const ARM_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
pub(super) const ARM_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
pub(super) const ARM_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;
pub(super) const ARM_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0008;
pub(super) const ARM_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_000C;
pub(super) const ARM_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF8;
pub(super) const ARM_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
pub(super) const ARM_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
pub(super) const ARM_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;
pub(super) const ARM_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0008;
pub(super) const ARM_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_000C;

pub(super) const THUMB_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
pub(super) const THUMB_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFE;
pub(super) const THUMB_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
pub(super) const THUMB_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0002;
pub(super) const THUMB_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;
pub(super) const THUMB_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0006;
pub(super) const THUMB_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
pub(super) const THUMB_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFE;
pub(super) const THUMB_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
pub(super) const THUMB_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0002;
pub(super) const THUMB_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;
pub(super) const THUMB_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0006;

pub(super) const ARM_IWRAM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 3] = [10, 6, 6];
pub(super) const ARM_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [9, 3, 6];
pub(super) const THUMB_IWRAM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 3] = [7, 3, 3];
pub(super) const THUMB_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [6, 1, 3];
pub(super) const ARM_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 5] = [22, 4, 10, 10, 10];
pub(super) const ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [26, 1, 1, 1, 10];
pub(super) const ARM_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [13, 4, 10, 10, 10, 10];
pub(super) const ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [11, 1, 5, 10, 10, 10];
pub(super) const ARM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [14, 4, 10, 10, 10, 10];
pub(super) const ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [18, 1, 1, 10, 10, 10];
pub(super) const ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 5] = [26, 10, 4, 4, 4];
pub(super) const ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [26, 1, 1, 1, 1];
pub(super) const ARM_ROM1_TO_ROM2_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [17, 10, 4, 4, 4, 4];
pub(super) const ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [21, 1, 4, 4, 4, 4];
pub(super) const ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [18, 10, 4, 4, 4, 4];
pub(super) const ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [20, 1, 4, 4, 4, 4];

pub(super) const THUMB_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [20, 2, 5, 5, 5, 5];
pub(super) const THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [22, 1, 1, 1, 1, 1];
pub(super) const THUMB_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [11, 2, 5, 5, 5, 5];
pub(super) const THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [15, 1, 1, 1, 5, 5];
pub(super) const THUMB_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [12, 2, 5, 5, 5, 5];
pub(super) const THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [14, 1, 1, 1, 5, 5];
pub(super) const THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [21, 5, 2, 2, 2, 2];
pub(super) const THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [21, 1, 1, 1, 1, 1];
pub(super) const THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [12, 5, 2, 2, 2, 2];
pub(super) const THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [12, 1, 1, 1, 2, 2];
pub(super) const THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [13, 5, 2, 2, 2, 2];
pub(super) const THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [13, 1, 1, 1, 1, 2];

pub(super) const ARM_IWRAM_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0xE8B0_0006;
pub(super) const ARM_EMPTY_STORE_MULTIPLE_OPCODE_BITS: u32 = 0xE8A0_0000;
pub(super) const ARM_STORE_MULTIPLE_OPCODE_BITS: u32 = 0xE8A0_00FE;
pub(super) const ARM_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0xE8B0_00FE;
pub(super) const ARM_MOVE_R1_OPCODE_BITS: u32 = 0xE3A0_1001;
pub(super) const ARM_MOVE_R2_OPCODE_BITS: u32 = 0xE3A0_2002;
pub(super) const ARM_MOVE_R3_OPCODE_BITS: u32 = 0xE3A0_3003;
pub(super) const ARM_MOVE_R4_OPCODE_BITS: u32 = 0xE3A0_4004;
pub(super) const ARM_MOVE_R5_OPCODE_BITS: u32 = 0xE3A0_5005;
pub(super) const ARM_MOVE_R8_OPCODE_BITS: u32 = 0xE3A0_8008;
pub(super) const ARM_MOVE_R9_OPCODE_BITS: u32 = 0xE3A0_9009;
pub(super) const ARM_MOVE_R10_OPCODE_BITS: u32 = 0xE3A0_A00A;
pub(super) const ARM_MOVE_R11_OPCODE_BITS: u32 = 0xE3A0_B00B;
pub(super) const ARM_MOVE_R12_OPCODE_BITS: u32 = 0xE3A0_C00C;

pub(super) const THUMB_IWRAM_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0x0000_C806;
pub(super) const THUMB_EMPTY_STORE_MULTIPLE_OPCODE_BITS: u32 = 0x0000_C000;
pub(super) const THUMB_STORE_MULTIPLE_OPCODE_BITS: u32 = 0x0000_C0FE;
pub(super) const THUMB_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0x0000_C8FE;
pub(super) const THUMB_MOVE_R1_OPCODE_BITS: u32 = 0x0000_2101;
pub(super) const THUMB_MOVE_R2_OPCODE_BITS: u32 = 0x0000_2202;
pub(super) const THUMB_MOVE_R3_OPCODE_BITS: u32 = 0x0000_2303;
pub(super) const THUMB_MOVE_R4_OPCODE_BITS: u32 = 0x0000_2404;
pub(super) const THUMB_MOVE_R5_OPCODE_BITS: u32 = 0x0000_2505;
pub(super) const THUMB_MOVE_R6_OPCODE_BITS: u32 = 0x0000_2606;
pub(super) const THUMB_NOP_OPCODE_BITS: u32 = 0x0000_46C0;

pub(super) const ARM_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_0140,
};
pub(super) const ARM_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_011C,
};
pub(super) const ARM_IWRAM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0300_0108,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0x1111_2222,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x3333_4444,
    },
];
pub(super) const ARM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 8] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0300_011C,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0x1111_1111,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x2222_2222,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x3333_3333,
    },
    RegisterExpectation {
        register_index: 4,
        value: 0x4444_4444,
    },
    RegisterExpectation {
        register_index: 5,
        value: 0x5555_5555,
    },
    RegisterExpectation {
        register_index: 6,
        value: 0x6666_6666,
    },
    RegisterExpectation {
        register_index: 7,
        value: 0x7777_7777,
    },
];

pub(super) const THUMB_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_0140,
};
pub(super) const THUMB_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_011C,
};
pub(super) const THUMB_IWRAM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0300_0108,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0x1111_2222,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x3333_4444,
    },
];
pub(super) const THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 8] = [
    RegisterExpectation {
        register_index: 0,
        value: 0x0300_011C,
    },
    RegisterExpectation {
        register_index: 1,
        value: 0x1111_1111,
    },
    RegisterExpectation {
        register_index: 2,
        value: 0x2222_2222,
    },
    RegisterExpectation {
        register_index: 3,
        value: 0x3333_3333,
    },
    RegisterExpectation {
        register_index: 4,
        value: 0x4444_4444,
    },
    RegisterExpectation {
        register_index: 5,
        value: 0x5555_5555,
    },
    RegisterExpectation {
        register_index: 6,
        value: 0x6666_6666,
    },
    RegisterExpectation {
        register_index: 7,
        value: 0x7777_7777,
    },
];

pub(super) const ARM_R1_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 1 };
pub(super) const ARM_R2_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
pub(super) const ARM_R3_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
pub(super) const ARM_R4_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
pub(super) const ARM_R5_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
pub(super) const ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 6,
    value: 0x6666_6666,
};
pub(super) const ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 7,
    value: 0x7777_7777,
};
pub(super) const ARM_R8_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 8, value: 8 };
pub(super) const ARM_R9_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 9, value: 9 };
pub(super) const ARM_R10_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 10, value: 10 };
pub(super) const ARM_R11_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 11, value: 11 };
pub(super) const ARM_R12_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 12, value: 12 };

pub(super) const THUMB_R1_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 1 };
pub(super) const THUMB_R2_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
pub(super) const THUMB_R3_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
pub(super) const THUMB_R4_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
pub(super) const THUMB_R5_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
pub(super) const THUMB_R6_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };

pub(super) const ARM_IWRAM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0014,
};
pub(super) const ARM_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_0014,
};
pub(super) const ARM_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_0018,
};
pub(super) const ARM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_0018,
};
pub(super) const ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_0014,
};
pub(super) const ARM_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_0018,
};
pub(super) const ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_0018,
};
pub(super) const THUMB_IWRAM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_000A,
};
pub(super) const THUMB_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_000C,
};
pub(super) const THUMB_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_000C,
};
pub(super) const THUMB_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_000C,
};
pub(super) const THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000C,
};
pub(super) const THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000C,
};
pub(super) const THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000C,
};
pub(super) const NO_ADDITIONAL_REGISTER_EXPECTATIONS: [RegisterExpectation; 0] = [];
pub(super) const ARM_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const ARM_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION,
];
pub(super) const ARM_SPECIAL_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const ARM_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION,
];
pub(super) const ARM_ROM1_TO_ROM2_SPECIAL_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const ARM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const THUMB_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    THUMB_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION,
];
pub(super) const THUMB_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION,
];
pub(super) const ARM_IWRAM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_IWRAM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const THUMB_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const THUMB_IWRAM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_IWRAM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
pub(super) const THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];

#[derive(Clone, Copy)]
pub(super) struct BlockTransferFallthroughStepExpectation<'a> {
    pub(super) instruction_address: u32,
    pub(super) opcode_bits: u32,
    pub(super) cycle_count: u32,
    pub(super) register_expectation: RegisterExpectation,
    pub(super) additional_register_expectations: &'a [RegisterExpectation],
    pub(super) prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
}

pub(super) fn assert_memory_word(
    machine: &GbaMachine,
    address: u32,
    expected_value: u32,
) {
    assert_eq!(
        u32::from_le_bytes([
            machine.memory_map.read_u8(address).unwrap(),
            machine.memory_map.read_u8(address + 1).unwrap(),
            machine.memory_map.read_u8(address + 2).unwrap(),
            machine.memory_map.read_u8(address + 3).unwrap(),
        ]),
        expected_value
    );
}

pub(super) fn assert_block_transfer_fallthrough_steps(
    machine: &mut GbaMachine,
    execution_mode: ArmExecutionMode,
    step_expectations: &[BlockTransferFallthroughStepExpectation<'_>],
) {
    for step_expectation in step_expectations {
        assert_next_instruction_step(
            machine,
            execution_mode,
            step_expectation.instruction_address,
            step_expectation.opcode_bits,
            step_expectation.cycle_count,
        );
        assert_register_expectation(machine, step_expectation.register_expectation);
        assert_register_expectations(machine, step_expectation.additional_register_expectations);
        assert_game_pak_prefetch_state(machine, step_expectation.prefetch_state);
    }
}

pub(super) fn assert_system_bank_register_expectations(
    machine: &mut GbaMachine,
    expected_registers: &[RegisterExpectation],
) {
    machine
        .with_arm7tdmi_register_file_mut(|register_file| {
            let current_privilege_mode = register_file.program_status_register().try_privilege_mode()?;
            register_file.set_privilege_mode(ArmPrivilegeMode::System)?;
            for expected_register in expected_registers {
                assert_eq!(register_file.read_register(expected_register.register_index)?, expected_register.value);
            }
            register_file.set_privilege_mode(current_privilege_mode)
        })
        .unwrap();
}
