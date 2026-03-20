use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode};

use super::super::super::GbaMachine;
use super::super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::prefetch_assertion_support::{
    assert_game_pak_prefetch_state, assert_next_instruction_step, assert_prefetch_cycle_counts, assert_register_expectation, assert_register_expectations,
};
use super::prefetch_scenarios::RegisterExpectation;

const BASELINE_WAITCNT: u16 = 0x0414;
const PREFETCHED_WAITCNT: u16 = 0x4414;
const IWRAM_BASELINE_WAITCNT: u16 = 0x0404;
const IWRAM_PREFETCHED_WAITCNT: u16 = 0x4404;

const ARM_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const ARM_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const ARM_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0008;
const THUMB_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0800_0000;
const THUMB_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
const THUMB_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;

const BLOCK_TRANSFER_FIRST_WORD_ADDRESS: u32 = 0x0300_0100;
const BLOCK_TRANSFER_SECOND_WORD_ADDRESS: u32 = 0x0300_0104;
const BLOCK_TRANSFER_LAST_WORD_ADDRESS: u32 = 0x0300_0118;

const ARM_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
const ARM_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const ARM_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const ARM_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;
const ARM_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0008;
const ARM_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_000C;
const ARM_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF8;
const ARM_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const ARM_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const ARM_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;
const ARM_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0008;
const ARM_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_000C;

const THUMB_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const THUMB_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFE;
const THUMB_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0000;
const THUMB_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0002;
const THUMB_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0004;
const THUMB_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0A00_0006;
const THUMB_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
const THUMB_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFE;
const THUMB_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0000;
const THUMB_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0002;
const THUMB_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0004;
const THUMB_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS: u32 = 0x0C00_0006;

const ARM_IWRAM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 3] = [10, 6, 6];
const ARM_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [9, 3, 6];
const THUMB_IWRAM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 3] = [7, 3, 3];
const THUMB_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 3] = [6, 1, 3];
const ARM_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 5] = [22, 4, 10, 10, 10];
const ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [26, 1, 1, 1, 10];
const ARM_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [13, 4, 10, 10, 10, 10];
const ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [11, 1, 5, 10, 10, 10];
const ARM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [14, 4, 10, 10, 10, 10];
const ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [18, 1, 1, 10, 10, 10];
const ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 5] = [26, 10, 4, 4, 4];
const ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 5] = [26, 1, 1, 1, 1];
const ARM_ROM1_TO_ROM2_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [17, 10, 4, 4, 4, 4];
const ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [21, 1, 4, 4, 4, 4];
const ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [18, 10, 4, 4, 4, 4];
const ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [20, 1, 4, 4, 4, 4];

const THUMB_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [20, 2, 5, 5, 5, 5];
const THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [22, 1, 1, 1, 1, 1];
const THUMB_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [11, 2, 5, 5, 5, 5];
const THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [15, 1, 1, 1, 5, 5];
const THUMB_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [12, 2, 5, 5, 5, 5];
const THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [14, 1, 1, 1, 5, 5];
const THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [21, 5, 2, 2, 2, 2];
const THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [21, 1, 1, 1, 1, 1];
const THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [12, 5, 2, 2, 2, 2];
const THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [12, 1, 1, 1, 2, 2];
const THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS: [u32; 6] = [13, 5, 2, 2, 2, 2];
const THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS: [u32; 6] = [13, 1, 1, 1, 1, 2];

const ARM_IWRAM_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0xE8B0_0006;
const ARM_EMPTY_STORE_MULTIPLE_OPCODE_BITS: u32 = 0xE8A0_0000;
const ARM_STORE_MULTIPLE_OPCODE_BITS: u32 = 0xE8A0_00FE;
const ARM_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0xE8B0_00FE;
const ARM_MOVE_R1_OPCODE_BITS: u32 = 0xE3A0_1001;
const ARM_MOVE_R2_OPCODE_BITS: u32 = 0xE3A0_2002;
const ARM_MOVE_R3_OPCODE_BITS: u32 = 0xE3A0_3003;
const ARM_MOVE_R4_OPCODE_BITS: u32 = 0xE3A0_4004;
const ARM_MOVE_R5_OPCODE_BITS: u32 = 0xE3A0_5005;
const ARM_MOVE_R8_OPCODE_BITS: u32 = 0xE3A0_8008;
const ARM_MOVE_R9_OPCODE_BITS: u32 = 0xE3A0_9009;
const ARM_MOVE_R10_OPCODE_BITS: u32 = 0xE3A0_A00A;
const ARM_MOVE_R11_OPCODE_BITS: u32 = 0xE3A0_B00B;
const ARM_MOVE_R12_OPCODE_BITS: u32 = 0xE3A0_C00C;

const THUMB_IWRAM_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0x0000_C806;
const THUMB_EMPTY_STORE_MULTIPLE_OPCODE_BITS: u32 = 0x0000_C000;
const THUMB_STORE_MULTIPLE_OPCODE_BITS: u32 = 0x0000_C0FE;
const THUMB_LOAD_MULTIPLE_OPCODE_BITS: u32 = 0x0000_C8FE;
const THUMB_MOVE_R1_OPCODE_BITS: u32 = 0x0000_2101;
const THUMB_MOVE_R2_OPCODE_BITS: u32 = 0x0000_2202;
const THUMB_MOVE_R3_OPCODE_BITS: u32 = 0x0000_2303;
const THUMB_MOVE_R4_OPCODE_BITS: u32 = 0x0000_2404;
const THUMB_MOVE_R5_OPCODE_BITS: u32 = 0x0000_2505;
const THUMB_MOVE_R6_OPCODE_BITS: u32 = 0x0000_2606;
const THUMB_NOP_OPCODE_BITS: u32 = 0x0000_46C0;

const ARM_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_0140,
};
const ARM_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_011C,
};
const ARM_IWRAM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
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
const ARM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 8] = [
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

const THUMB_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_0140,
};
const THUMB_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 0,
    value: 0x0300_011C,
};
const THUMB_IWRAM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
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
const THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS: [RegisterExpectation; 8] = [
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

const ARM_R1_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 1 };
const ARM_R2_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
const ARM_R3_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const ARM_R4_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const ARM_R5_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
const ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 6,
    value: 0x6666_6666,
};
const ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 7,
    value: 0x7777_7777,
};
const ARM_R8_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 8, value: 8 };
const ARM_R9_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 9, value: 9 };
const ARM_R10_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 10, value: 10 };
const ARM_R11_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 11, value: 11 };
const ARM_R12_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 12, value: 12 };

const THUMB_R1_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 1 };
const THUMB_R2_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 2 };
const THUMB_R3_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const THUMB_R4_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 4, value: 4 };
const THUMB_R5_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
const THUMB_R6_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };

const ARM_IWRAM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_0014,
};
const ARM_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_0014,
};
const ARM_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_0018,
};
const ARM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_0018,
};
const ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_0014,
};
const ARM_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_0018,
};
const ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_0018,
};
const THUMB_IWRAM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0800_000A,
};
const THUMB_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_000C,
};
const THUMB_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_000C,
};
const THUMB_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0A00_000C,
};
const THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000C,
};
const THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000C,
};
const THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: ARM_PROGRAM_COUNTER_REGISTER_INDEX,
    value: 0x0C00_000C,
};
const NO_ADDITIONAL_REGISTER_EXPECTATIONS: [RegisterExpectation; 0] = [];
const ARM_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
const ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
const ARM_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION,
];
const ARM_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION,
];
const ARM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [ARM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
const ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
const THUMB_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    THUMB_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION,
];
const THUMB_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
const THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
const THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 3] = [
    ARM_R6_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    ARM_R7_BLOCK_TRANSFER_REGISTER_EXPECTATION,
    THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION,
];
const ARM_IWRAM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [ARM_IWRAM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
const THUMB_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] = [THUMB_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
const THUMB_IWRAM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_IWRAM_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];
const THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS: [RegisterExpectation; 1] =
    [THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_PROGRAM_COUNTER_EXPECTATION];

#[derive(Clone, Copy)]
struct BlockTransferFallthroughStepExpectation<'a> {
    instruction_address: u32,
    opcode_bits: u32,
    cycle_count: u32,
    register_expectation: RegisterExpectation,
    additional_register_expectations: &'a [RegisterExpectation],
    prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
}

fn assert_memory_word(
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

fn assert_block_transfer_fallthrough_steps(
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

pub(in super::super) fn assert_arm_iwram_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        IWRAM_BASELINE_WAITCNT,
        IWRAM_PREFETCHED_WAITCNT,
        ARM_IWRAM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(IWRAM_PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        ARM_IWRAM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &ARM_IWRAM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0004, 1)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
                cycle_count: ARM_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
                cycle_count: ARM_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_IWRAM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_thumb_iwram_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        IWRAM_BASELINE_WAITCNT,
        IWRAM_PREFETCHED_WAITCNT,
        THUMB_IWRAM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(IWRAM_PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_IWRAM_LOAD_MULTIPLE_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_IWRAM_LOAD_MULTIPLE_OPCODE_BITS,
        THUMB_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &THUMB_IWRAM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0800_0002, 1)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_IWRAM_LOAD_MULTIPLE_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
                cycle_count: THUMB_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_IWRAM_LOAD_MULTIPLE_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
                cycle_count: THUMB_IWRAM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_IWRAM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_thumb_rom0_to_rom1_empty_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_EMPTY_STORE_MULTIPLE_OPCODE_BITS,
        THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x0A00_0002);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 5)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R2_OPCODE_BITS,
                cycle_count: THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
                cycle_count: THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0002, 3)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
                cycle_count: THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0004, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R5_OPCODE_BITS,
                cycle_count: THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0006, 1)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R6_OPCODE_BITS,
                cycle_count: THUMB_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_R6_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_thumb_rom0_to_rom1_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_STORE_MULTIPLE_OPCODE_BITS,
        THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x1111_1111);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_SECOND_WORD_ADDRESS, 0x2222_2222);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_LAST_WORD_ADDRESS, 0x7777_7777);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 3)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R1_OPCODE_BITS,
                cycle_count: THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R2_OPCODE_BITS,
                cycle_count: THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0002, 1)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
                cycle_count: THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
                cycle_count: THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R5_OPCODE_BITS,
                cycle_count: THUMB_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_arm_rom0_to_rom1_empty_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        ARM_EMPTY_STORE_MULTIPLE_OPCODE_BITS,
        ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x0A00_0004);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 6)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R1_OPCODE_BITS,
                cycle_count: ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R2_OPCODE_BITS,
                cycle_count: ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0004, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
                cycle_count: ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
                cycle_count: ARM_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_arm_rom0_to_rom1_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        ARM_STORE_MULTIPLE_OPCODE_BITS,
        ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x1111_1111);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_SECOND_WORD_ADDRESS, 0x2222_2222);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_LAST_WORD_ADDRESS, 0x7777_7777);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 3)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R1_OPCODE_BITS,
                cycle_count: ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 1)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R2_OPCODE_BITS,
                cycle_count: ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
                cycle_count: ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
                cycle_count: ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R5_OPCODE_BITS,
                cycle_count: ARM_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: ARM_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_arm_rom0_to_rom1_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &ARM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFC, 4)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R8_OPCODE_BITS,
                cycle_count: ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R8_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R9_OPCODE_BITS,
                cycle_count: ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R9_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R10_OPCODE_BITS,
                cycle_count: ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R10_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R11_OPCODE_BITS,
                cycle_count: ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R11_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R12_OPCODE_BITS,
                cycle_count: ARM_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: ARM_R12_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_thumb_rom0_to_rom1_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_LOAD_MULTIPLE_OPCODE_BITS,
        THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x09FF_FFFE, 3)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[0],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0000, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[2],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0A00_0002, 1)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[4],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[6],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[7],
                additional_register_expectations: &THUMB_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_thumb_rom1_to_rom2_empty_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_EMPTY_STORE_MULTIPLE_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x0C00_0002);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 8)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R2_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 7)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0002, 6)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 5)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R5_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0006, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R6_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_R6_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0008, 3)),
            },
        ],
    );
}

pub(in super::super) fn assert_thumb_rom1_to_rom2_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_STORE_MULTIPLE_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, THUMB_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x1111_1111);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_SECOND_WORD_ADDRESS, 0x2222_2222);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_LAST_WORD_ADDRESS, 0x7777_7777);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 3)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R1_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R2_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0002, 1)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R3_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R4_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_MOVE_R5_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &THUMB_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_arm_rom1_to_rom2_empty_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        ARM_EMPTY_STORE_MULTIPLE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_EMPTY_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x0C00_0004);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 8)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R1_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 6)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R2_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 4)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0008, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_ROM1_TO_ROM2_EMPTY_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_arm_rom1_to_rom2_store_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_STORE_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        ARM_STORE_MULTIPLE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectation(&prefetched_machine, ARM_STORE_MULTIPLE_SOURCE_REGISTER_EXPECTATION);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_FIRST_WORD_ADDRESS, 0x1111_1111);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_SECOND_WORD_ADDRESS, 0x2222_2222);
    assert_memory_word(&prefetched_machine, BLOCK_TRANSFER_LAST_WORD_ADDRESS, 0x7777_7777);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R1_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R1_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R2_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R2_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R3_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R3_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R4_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R4_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R5_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_STORE_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: ARM_R5_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_ROM1_TO_ROM2_STORE_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_arm_rom1_to_rom2_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        ARM_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_OPCODE_BITS,
        ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &ARM_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFC, 2)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Arm,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R8_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: ARM_R8_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R9_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: ARM_R9_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R10_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: ARM_R10_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R11_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: ARM_R11_REGISTER_EXPECTATION,
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: ARM_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: ARM_MOVE_R12_OPCODE_BITS,
                cycle_count: ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: ARM_R12_REGISTER_EXPECTATION,
                additional_register_expectations: &ARM_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}

pub(in super::super) fn assert_thumb_rom1_to_rom2_load_multiple_prefetch_behavior(build_machine: fn(u16) -> GbaMachine) {
    assert_prefetch_cycle_counts(
        build_machine,
        BASELINE_WAITCNT,
        PREFETCHED_WAITCNT,
        THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_BASELINE_CYCLE_COUNTS,
        THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS,
    );

    let mut prefetched_machine = build_machine(PREFETCHED_WAITCNT);

    assert_next_instruction_step(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        THUMB_ROM1_TO_ROM2_BOUNDARY_SOURCE_INSTRUCTION_ADDRESS,
        THUMB_LOAD_MULTIPLE_OPCODE_BITS,
        THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[0],
    );
    assert_register_expectations(&prefetched_machine, &THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS);
    assert_game_pak_prefetch_state(&prefetched_machine, Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0BFF_FFFE, 4)));
    assert_block_transfer_fallthrough_steps(
        &mut prefetched_machine,
        ArmExecutionMode::Thumb,
        &[
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIRST_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[1],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[0],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0000, 3)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_SECOND_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[2],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[2],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0002, 2)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_THIRD_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[3],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[4],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(0x0C00_0004, 1)),
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FOURTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[4],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[6],
                additional_register_expectations: &NO_ADDITIONAL_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
            BlockTransferFallthroughStepExpectation {
                instruction_address: THUMB_ROM1_TO_ROM2_BOUNDARY_FIFTH_FALLTHROUGH_INSTRUCTION_ADDRESS,
                opcode_bits: THUMB_NOP_OPCODE_BITS,
                cycle_count: THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_PREFETCHED_CYCLE_COUNTS[5],
                register_expectation: THUMB_LOAD_MULTIPLE_SOURCE_REGISTER_EXPECTATIONS[7],
                additional_register_expectations: &THUMB_ROM1_TO_ROM2_LOAD_MULTIPLE_FINAL_FALLTHROUGH_EXTRA_REGISTER_EXPECTATIONS,
                prefetch_state: None,
            },
        ],
    );
}
