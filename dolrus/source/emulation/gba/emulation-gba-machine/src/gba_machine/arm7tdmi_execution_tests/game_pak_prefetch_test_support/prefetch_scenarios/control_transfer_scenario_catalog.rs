pub(in super::super::super) use super::super::super::execution_test_support::GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS;
use super::super::super::execution_test_support::{
    ArmGamePakPrefetchControlTransferScenario, GamePakPrefetchTargetOpcode, ThumbGamePakPrefetchControlTransferScenario,
};
use super::prefetch_expectation_types::RegisterExpectation;

const EMPTY_REGISTER_WRITES: &[(usize, u32)] = &[];
const ARM_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS)];
const ARM_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)];
const ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(2, GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS)];
const ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS + 1)];
const ARM_ROM1_TO_ROM2_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(2, GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS)];
const ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS + 1)];
const THUMB_BRANCH_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xE00D];
const THUMB_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xF000, 0xF80D];
const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_CONTROL_TRANSFER_OPCODES: &[u16] = &[0x46C7];
const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(8, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)];
const THUMB_BRANCH_EXCHANGE_TO_ARM_CONTROL_TRANSFER_OPCODES: &[u16] = &[0x4718];
const THUMB_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS)];
const THUMB_ROM0_TO_ROM1_BRANCH_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xE010];
const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES: &[u16] = &[0xF000, 0xF810];
const THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(8, GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS + 1)];
const THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS)];
const THUMB_ROM1_TO_ROM2_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(8, GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS + 1)];
const THUMB_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS)];

pub(super) const ARM_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
pub(super) const THUMB_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
pub(super) const ARM_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
pub(super) const THUMB_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
pub(super) const ARM_GAME_PAK_TARGET_CYCLE_COUNT: u32 = 6;
pub(super) const THUMB_GAME_PAK_TARGET_CYCLE_COUNT: u32 = 3;
pub(super) const SINGLE_CONTROL_TRANSFER_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
pub(super) const ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(0, 0x0300_0108), (1, 0xAAAA_0001)];
pub(super) const ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(1, 0xBBBB_0002)];
pub(super) const ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(0, 0x0300_0140)];
pub(super) const ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(0, 0x0300_0100)];
pub(super) const THUMB_POP_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(0, 0xCAFE_BABE), (13, 0x0300_0108)];
pub(super) const THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(0, 0x0300_0140)];
pub(super) const ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
pub(super) const ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation =
    RegisterExpectation { register_index: 2, value: 7 };
pub(super) const ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation =
    RegisterExpectation { register_index: 2, value: 7 };
pub(super) const STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
pub(super) const THUMB_BRANCH_WITH_LINK_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };
pub(super) const THUMB_POP_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 5 };
pub(super) const ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
pub(super) const THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation =
    RegisterExpectation { register_index: 1, value: 5 };
pub(super) const ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS: u32 = 0xE3A0_3003;
pub(super) const ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS: u32 = 0x0000_2207;
pub(super) const STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS: u32 = 0x0000_2505;
pub(super) const THUMB_POP_PROGRAM_COUNTER_TARGET_OPCODE_BITS: u32 = 0x0000_2105;
pub(super) const THUMB_BRANCH_WITH_LINK_TARGET_OPCODE_BITS: u32 = 0x0000_2606;
pub(super) const ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0xE8B0_8002;
pub(super) const ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0xE8D0_8002;
pub(super) const ARM_EMPTY_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0xE8D0_0000;
pub(super) const THUMB_POP_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0x0000_BD01;
pub(super) const ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0xE8B0_0000;
pub(super) const THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0x0000_C800;
pub(super) const ARM_STATUS_RESTORING_REGISTER_MOVE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0xE1B0_F002;
pub(super) const ARM_STATUS_RESTORING_IMMEDIATE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0xE3B0_F001;
pub(super) const THUMB_BRANCH_WITH_LINK_BRANCH_PREFIX_OPCODE_BITS: u32 = 0x0000_F000;
pub(super) const THUMB_BRANCH_WITH_LINK_BRANCH_SUFFIX_OPCODE_BITS: u32 = 0x0000_F80D;
pub(super) const THUMB_BRANCH_WITH_LINK_BRANCH_PREFIX_LINK_REGISTER_VALUE: u32 = 0x0800_0006;
pub(super) const THUMB_BRANCH_WITH_LINK_BRANCH_SUFFIX_LINK_REGISTER_VALUE: u32 = 0x0800_0007;
pub(super) const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_SUFFIX_OPCODE_BITS: u32 = 0x0000_F810;
pub(super) const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_PREFIX_LINK_REGISTER_VALUE: u32 = 0x0A00_0000;
pub(super) const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_SUFFIX_LINK_REGISTER_VALUE: u32 = 0x0A00_0001;
pub(super) const ARM_BRANCH_WITH_LINK_LINK_REGISTER_VALUE: u32 = 0x0800_0008;
pub(super) const ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_LINK_REGISTER_VALUE: u32 = 0x09FF_FFFC;
pub(super) const ARM_ROM1_TO_ROM2_BRANCH_WITH_LINK_LINK_REGISTER_VALUE: u32 = 0x0BFF_FFFC;
pub(super) const ARM_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
pub(super) const ARM_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
pub(super) const THUMB_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
pub(super) const THUMB_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
pub(super) const GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS: u32 = 0x0A00_0020;
pub(super) const ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT: u32 = 10;
pub(super) const THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT: u32 = 5;
pub(super) const THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_BRANCH_PREFIX_LINK_REGISTER_VALUE: u32 = 0x0C00_0000;
pub(super) const THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_BRANCH_SUFFIX_LINK_REGISTER_VALUE: u32 = 0x0C00_0001;
pub(super) const ARM_ROM1_TO_ROM2_BLOCK_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF8;
pub(super) const ARM_ROM1_TO_ROM2_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFF8;
pub(super) const THUMB_ROM1_TO_ROM2_BLOCK_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
pub(super) const THUMB_ROM1_TO_ROM2_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0BFF_FFFC;
pub(super) const GAME_PAK_PREFETCH_ROM2_TARGET_INSTRUCTION_ADDRESS: u32 = 0x0C00_0020;
pub(super) const ARM_GAME_PAK_ROM2_TARGET_CYCLE_COUNT: u32 = 4;
pub(super) const THUMB_GAME_PAK_ROM2_TARGET_CYCLE_COUNT: u32 = 2;

pub(in super::super::super) const ARM_BRANCH_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xEA00_0005,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xEB00_0005,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_5005),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE1A0_F002,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_6006),
        register_writes: ARM_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(in super::super::super) const ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE12F_FF13,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
        register_writes: ARM_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES,
    };
pub(in super::super::super) const ARM_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xEA00_0008,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xEB00_0008,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_5005),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE1A0_F002,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_6006),
        register_writes: ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(in super::super::super) const ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE12F_FF13,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
        register_writes: ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES,
    };
pub(in super::super::super) const ARM_ROM1_TO_ROM2_BRANCH_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xEA00_0008,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const ARM_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xEB00_0008,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_5005),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const ARM_ROM1_TO_ROM2_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE1A0_F002,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_6006),
        register_writes: ARM_ROM1_TO_ROM2_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(in super::super::super) const ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE12F_FF13,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
        register_writes: ARM_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES,
    };
pub(in super::super::super) const THUMB_BRANCH_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_BRANCH_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(in super::super::super) const THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_BRANCH_EXCHANGE_TO_ARM_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
        register_writes: THUMB_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES,
    };
pub(in super::super::super) const THUMB_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_ROM0_TO_ROM1_BRANCH_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<
    'static,
> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
    register_writes: THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
};
pub(in super::super::super) const THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_BRANCH_EXCHANGE_TO_ARM_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
        register_writes: THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES,
    };
pub(in super::super::super) const THUMB_ROM1_TO_ROM2_BRANCH_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_ROM0_TO_ROM1_BRANCH_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const THUMB_ROM1_TO_ROM2_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super::super) const THUMB_ROM1_TO_ROM2_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<
    'static,
> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
    register_writes: THUMB_ROM1_TO_ROM2_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
};
pub(in super::super::super) const THUMB_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_BRANCH_EXCHANGE_TO_ARM_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
        register_writes: THUMB_ROM1_TO_ROM2_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES,
    };

#[derive(Clone, Copy)]
pub(in super::super::super) enum GamePakSingleControlTransferPrefetchScenario {
    ArmBranch,
    ArmBranchWithLink,
    ArmRegisterMoveProgramCounter,
    ArmBranchExchangeToThumb,
    ThumbBranch,
    ThumbHighRegisterMoveProgramCounter,
    ThumbBranchExchangeToArm,
}

#[derive(Clone, Copy)]
pub(in super::super::super) enum GamePakRom0ToRom1SingleControlTransferPrefetchScenario {
    ArmBranch,
    ArmBranchWithLink,
    ArmRegisterMoveProgramCounter,
    ArmBranchExchangeToThumb,
    ThumbBranch,
    ThumbHighRegisterMoveProgramCounter,
    ThumbBranchExchangeToArm,
}

#[derive(Clone, Copy)]
pub(in super::super::super) enum GamePakRom1ToRom2SingleControlTransferPrefetchScenario {
    ArmBranch,
    ArmBranchWithLink,
    ArmRegisterMoveProgramCounter,
    ArmBranchExchangeToThumb,
    ThumbBranch,
    ThumbHighRegisterMoveProgramCounter,
    ThumbBranchExchangeToArm,
}

#[derive(Clone, Copy)]
pub(in super::super::super) enum GamePakBlockTransferControlTransferPrefetchScenario {
    ArmEmptyLoadMultipleProgramCounter,
    ArmEmptySpecialLoadMultipleProgramCounter,
    ArmLoadMultipleProgramCounter,
    ArmSpecialLoadMultipleProgramCounter,
    ThumbEmptyLoadMultipleProgramCounter,
    ThumbPopProgramCounter,
}

#[derive(Clone, Copy)]
pub(in super::super::super) enum GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario {
    ArmEmptyLoadMultipleProgramCounter,
    ArmEmptySpecialLoadMultipleProgramCounter,
    ArmLoadMultipleProgramCounter,
    ArmSpecialLoadMultipleProgramCounter,
    ThumbPopProgramCounter,
    ThumbEmptyLoadMultipleProgramCounter,
}

#[derive(Clone, Copy)]
pub(in super::super::super) enum GamePakRom1ToRom2BlockTransferControlTransferPrefetchScenario {
    ArmEmptyLoadMultipleProgramCounter,
    ArmEmptySpecialLoadMultipleProgramCounter,
    ArmLoadMultipleProgramCounter,
    ArmSpecialLoadMultipleProgramCounter,
    ThumbPopProgramCounter,
    ThumbEmptyLoadMultipleProgramCounter,
}

#[derive(Clone, Copy)]
pub(in super::super::super) enum GamePakStatusRestoringControlTransferPrefetchScenario {
    ArmRegisterMoveProgramCounter,
    ArmImmediateProgramCounter,
}

#[derive(Clone, Copy)]
pub(in super::super::super) enum GamePakRom0ToRom1StatusRestoringControlTransferPrefetchScenario {
    ArmRegisterMoveProgramCounter,
    ArmImmediateProgramCounter,
}

#[derive(Clone, Copy)]
pub(in super::super::super) enum GamePakRom1ToRom2StatusRestoringControlTransferPrefetchScenario {
    ArmRegisterMoveProgramCounter,
    ArmImmediateProgramCounter,
}
