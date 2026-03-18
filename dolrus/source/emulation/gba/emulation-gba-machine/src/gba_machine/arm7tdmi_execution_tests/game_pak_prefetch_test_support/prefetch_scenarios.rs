use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode};

pub(in super::super) use super::super::execution_test_support::GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS;
use super::super::execution_test_support::{
    ArmGamePakPrefetchControlTransferScenario, GamePakPrefetchTargetOpcode, ThumbGamePakPrefetchControlTransferScenario,
};

const EMPTY_REGISTER_WRITES: &[(usize, u32)] = &[];
const ARM_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(2, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS)];
const ARM_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS + 1)];
const ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES: &[(usize, u32)] = &[(2, GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS)];
const ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES: &[(usize, u32)] = &[(3, GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS + 1)];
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
const ARM_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS: u32 = 0xE590_1000;
const THUMB_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS: u32 = 0x0000_6801;
const ARM_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0800_0004;
const THUMB_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x0800_0002;
const ARM_GAME_PAK_TARGET_CYCLE_COUNT: u32 = 6;
const THUMB_GAME_PAK_TARGET_CYCLE_COUNT: u32 = 3;
const SINGLE_CONTROL_TRANSFER_SOURCE_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation {
    register_index: 1,
    value: 0xCAFE_BABE,
};
const ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(0, 0x0300_0108), (1, 0xAAAA_0001)];
const ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(1, 0xBBBB_0002)];
const ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(0, 0x0300_0140)];
const THUMB_POP_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(0, 0xCAFE_BABE), (13, 0x0300_0108)];
const THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS: &[(usize, u32)] = &[(0, 0x0300_0140)];
const ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 2, value: 7 };
const STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 5, value: 5 };
const THUMB_BRANCH_WITH_LINK_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 6, value: 6 };
const THUMB_POP_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 5 };
const ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 3, value: 3 };
const THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION: RegisterExpectation = RegisterExpectation { register_index: 1, value: 5 };
const ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS: u32 = 0xE3A0_3003;
const ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS: u32 = 0x0000_2207;
const STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS: u32 = 0x0000_2505;
const THUMB_POP_PROGRAM_COUNTER_TARGET_OPCODE_BITS: u32 = 0x0000_2105;
const THUMB_BRANCH_WITH_LINK_TARGET_OPCODE_BITS: u32 = 0x0000_2606;
const ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0xE8B0_8002;
const ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0xE8D0_8002;
const THUMB_POP_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0x0000_BD01;
const ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0xE8B0_0000;
const THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0x0000_C800;
const ARM_STATUS_RESTORING_REGISTER_MOVE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0xE1B0_F002;
const ARM_STATUS_RESTORING_IMMEDIATE_PROGRAM_COUNTER_OPCODE_BITS: u32 = 0xE3B0_F001;
const THUMB_BRANCH_WITH_LINK_BRANCH_PREFIX_OPCODE_BITS: u32 = 0x0000_F000;
const THUMB_BRANCH_WITH_LINK_BRANCH_SUFFIX_OPCODE_BITS: u32 = 0x0000_F80D;
const THUMB_BRANCH_WITH_LINK_BRANCH_PREFIX_LINK_REGISTER_VALUE: u32 = 0x0800_0006;
const THUMB_BRANCH_WITH_LINK_BRANCH_SUFFIX_LINK_REGISTER_VALUE: u32 = 0x0800_0007;
const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_SUFFIX_OPCODE_BITS: u32 = 0x0000_F810;
const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_PREFIX_LINK_REGISTER_VALUE: u32 = 0x0A00_0000;
const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_SUFFIX_LINK_REGISTER_VALUE: u32 = 0x0A00_0001;
const ARM_BRANCH_WITH_LINK_LINK_REGISTER_VALUE: u32 = 0x0800_0008;
const ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_LINK_REGISTER_VALUE: u32 = 0x09FF_FFFC;
const ARM_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_OPCODE_BITS: u32 = 0xE590_F000;
const ARM_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS: u32 = 0xE5B0_F004;
const ARM_HALFWORD_PROGRAM_COUNTER_LOAD_OPCODE_BITS: u32 = 0xE1D0_F0B0;
const ARM_HALFWORD_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS: u32 = 0xE1F0_F0B4;
const ARM_SIGNED_BYTE_PROGRAM_COUNTER_LOAD_OPCODE_BITS: u32 = 0xE1D0_F0D0;
const ARM_SIGNED_BYTE_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS: u32 = 0xE1F0_F0D4;
const ARM_SIGNED_HALFWORD_PROGRAM_COUNTER_LOAD_OPCODE_BITS: u32 = 0xE1D0_F0F0;
const ARM_SIGNED_HALFWORD_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS: u32 = 0xE1F0_F0F4;
const ARM_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
const ARM_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFF8;
const THUMB_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const THUMB_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS: u32 = 0x09FF_FFFC;
const GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS: u32 = 0x0A00_0020;
const ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT: u32 = 10;
const THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT: u32 = 5;

pub(in super::super) const ARM_BRANCH_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> = ArmGamePakPrefetchControlTransferScenario {
    control_transfer_opcode: 0xEA00_0005,
    target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
    register_writes: EMPTY_REGISTER_WRITES,
};
pub(in super::super) const ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xEB00_0005,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_5005),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super) const ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE1A0_F002,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_6006),
        register_writes: ARM_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(in super::super) const ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE12F_FF13,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
        register_writes: ARM_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES,
    };
pub(in super::super) const ARM_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xEA00_0008,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super) const ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xEB00_0008,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_5005),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super) const ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE1A0_F002,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_6006),
        register_writes: ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(in super::super) const ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO: ArmGamePakPrefetchControlTransferScenario<'static> =
    ArmGamePakPrefetchControlTransferScenario {
        control_transfer_opcode: 0xE12F_FF13,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
        register_writes: ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_REGISTER_WRITES,
    };
pub(in super::super) const THUMB_BRANCH_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> = ThumbGamePakPrefetchControlTransferScenario {
    control_transfer_opcodes: THUMB_BRANCH_CONTROL_TRANSFER_OPCODES,
    target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
    register_writes: EMPTY_REGISTER_WRITES,
};
pub(in super::super) const THUMB_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super) const THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(in super::super) const THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_BRANCH_EXCHANGE_TO_ARM_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
        register_writes: THUMB_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES,
    };
pub(in super::super) const THUMB_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_ROM0_TO_ROM1_BRANCH_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2505),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super) const THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: EMPTY_REGISTER_WRITES,
    };
pub(in super::super) const THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Thumb(0x2606),
        register_writes: THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_REGISTER_WRITES,
    };
pub(in super::super) const THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO: ThumbGamePakPrefetchControlTransferScenario<'static> =
    ThumbGamePakPrefetchControlTransferScenario {
        control_transfer_opcodes: THUMB_BRANCH_EXCHANGE_TO_ARM_CONTROL_TRANSFER_OPCODES,
        target_opcode: GamePakPrefetchTargetOpcode::Arm(0xE3A0_4004),
        register_writes: THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_REGISTER_WRITES,
    };

#[derive(Clone, Copy)]
pub(in super::super) enum GamePakSingleControlTransferPrefetchScenario {
    ArmBranch,
    ArmBranchWithLink,
    ArmRegisterMoveProgramCounter,
    ArmBranchExchangeToThumb,
    ThumbBranch,
    ThumbHighRegisterMoveProgramCounter,
    ThumbBranchExchangeToArm,
}

#[derive(Clone, Copy)]
pub(in super::super) enum GamePakRom0ToRom1SingleControlTransferPrefetchScenario {
    ArmBranch,
    ArmBranchWithLink,
    ArmRegisterMoveProgramCounter,
    ArmBranchExchangeToThumb,
    ThumbBranch,
    ThumbHighRegisterMoveProgramCounter,
    ThumbBranchExchangeToArm,
}

#[derive(Clone, Copy)]
pub(in super::super) enum GamePakBlockTransferControlTransferPrefetchScenario {
    ArmLoadMultipleProgramCounter,
    ArmSpecialLoadMultipleProgramCounter,
    ThumbPopProgramCounter,
}

#[derive(Clone, Copy)]
pub(in super::super) enum GamePakRom0ToRom1BlockTransferControlTransferPrefetchScenario {
    ArmEmptyLoadMultipleProgramCounter,
    ArmLoadMultipleProgramCounter,
    ArmSpecialLoadMultipleProgramCounter,
    ThumbPopProgramCounter,
    ThumbEmptyLoadMultipleProgramCounter,
}

#[derive(Clone, Copy)]
pub(in super::super) enum GamePakStatusRestoringControlTransferPrefetchScenario {
    ArmRegisterMoveProgramCounter,
    ArmImmediateProgramCounter,
}

#[derive(Clone, Copy)]
pub(in super::super) enum GamePakRom0ToRom1StatusRestoringControlTransferPrefetchScenario {
    ArmRegisterMoveProgramCounter,
    ArmImmediateProgramCounter,
}

pub(in super::super) fn arm_single_data_transfer_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::NonRom,
        ArmProgramCounterLoadPrefetchTarget::GamePak,
        arm_program_counter_load_opcode(
            ARM_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
}

pub(in super::super) fn arm_halfword_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::NonRom,
        ArmProgramCounterLoadPrefetchTarget::Bios,
        arm_program_counter_load_opcode(
            ARM_HALFWORD_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_HALFWORD_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
}

pub(in super::super) fn arm_signed_byte_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::NonRom,
        ArmProgramCounterLoadPrefetchTarget::Bios,
        arm_program_counter_load_opcode(
            ARM_SIGNED_BYTE_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_SIGNED_BYTE_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
}

pub(in super::super) fn arm_signed_halfword_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::NonRom,
        ArmProgramCounterLoadPrefetchTarget::Bios,
        arm_program_counter_load_opcode(
            ARM_SIGNED_HALFWORD_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_SIGNED_HALFWORD_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
}

pub(in super::super) fn arm_rom0_to_rom1_single_data_transfer_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::Rom0ToRom1,
        ArmProgramCounterLoadPrefetchTarget::GamePak,
        arm_program_counter_load_opcode(
            ARM_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
}

pub(in super::super) fn arm_rom0_to_rom1_halfword_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::Rom0ToRom1,
        ArmProgramCounterLoadPrefetchTarget::Bios,
        arm_program_counter_load_opcode(
            ARM_HALFWORD_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_HALFWORD_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
}

pub(in super::super) fn arm_rom0_to_rom1_signed_byte_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::Rom0ToRom1,
        ArmProgramCounterLoadPrefetchTarget::Bios,
        arm_program_counter_load_opcode(
            ARM_SIGNED_BYTE_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_SIGNED_BYTE_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
}

pub(in super::super) fn arm_rom0_to_rom1_signed_halfword_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::Rom0ToRom1,
        ArmProgramCounterLoadPrefetchTarget::Bios,
        arm_program_counter_load_opcode(
            ARM_SIGNED_HALFWORD_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_SIGNED_HALFWORD_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
}

pub(in super::super) fn arm_branch_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    arm_single_control_transfer_prefetch_expectation(
        ARM_BRANCH_PREFETCH_SCENARIO,
        19,
        14,
        None,
        None,
        RegisterExpectation { register_index: 4, value: 4 },
    )
}

pub(in super::super) fn arm_branch_with_link_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    arm_single_control_transfer_prefetch_expectation(
        ARM_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
        19,
        14,
        None,
        Some(RegisterExpectation {
            register_index: ARM_LINK_REGISTER_INDEX,
            value: ARM_BRANCH_WITH_LINK_LINK_REGISTER_VALUE,
        }),
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super) fn arm_register_move_program_counter_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    arm_single_control_transfer_prefetch_expectation(
        ARM_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        19,
        14,
        None,
        None,
        RegisterExpectation { register_index: 6, value: 6 },
    )
}

pub(in super::super) fn arm_branch_exchange_program_counter_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    arm_single_control_transfer_prefetch_expectation(
        ARM_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
        13,
        8,
        Some(ArmExecutionMode::Thumb),
        None,
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super) fn thumb_branch_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    thumb_single_control_transfer_prefetch_expectation(
        THUMB_BRANCH_PREFETCH_SCENARIO,
        10,
        8,
        None,
        None,
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super) fn thumb_high_register_move_program_counter_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    thumb_single_control_transfer_prefetch_expectation(
        THUMB_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        10,
        8,
        None,
        None,
        RegisterExpectation { register_index: 6, value: 6 },
    )
}

pub(in super::super) fn thumb_branch_exchange_program_counter_control_transfer_prefetch_expectation() -> SingleControlTransferPrefetchExpectation {
    thumb_single_control_transfer_prefetch_expectation(
        THUMB_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
        16,
        14,
        Some(ArmExecutionMode::Arm),
        None,
        RegisterExpectation { register_index: 4, value: 4 },
    )
}

fn arm_single_control_transfer_prefetch_expectation(
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_register_expectation: RegisterExpectation,
) -> SingleControlTransferPrefetchExpectation {
    let (target_execution_mode, target_opcode_bits, target_cycle_count) = single_control_transfer_target_expectation(scenario.target_opcode);

    SingleControlTransferPrefetchExpectation {
        source_execution_mode: ArmExecutionMode::Arm,
        source_opcode_bits: ARM_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS,
        source_register_expectation: SINGLE_CONTROL_TRANSFER_SOURCE_REGISTER_EXPECTATION,
        control_transfer_execution_mode: ArmExecutionMode::Arm,
        control_transfer_instruction_address: ARM_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        control_transfer_opcode_bits: scenario.control_transfer_opcode,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectation,
        target_execution_mode,
        target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

fn thumb_single_control_transfer_prefetch_expectation(
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_register_expectation: RegisterExpectation,
) -> SingleControlTransferPrefetchExpectation {
    assert_eq!(scenario.control_transfer_opcodes.len(), 1);

    let (target_execution_mode, target_opcode_bits, target_cycle_count) = single_control_transfer_target_expectation(scenario.target_opcode);

    SingleControlTransferPrefetchExpectation {
        source_execution_mode: ArmExecutionMode::Thumb,
        source_opcode_bits: THUMB_SINGLE_CONTROL_TRANSFER_SOURCE_OPCODE_BITS,
        source_register_expectation: SINGLE_CONTROL_TRANSFER_SOURCE_REGISTER_EXPECTATION,
        control_transfer_execution_mode: ArmExecutionMode::Thumb,
        control_transfer_instruction_address: THUMB_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        control_transfer_opcode_bits: u32::from(scenario.control_transfer_opcodes[0]),
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectation,
        target_execution_mode,
        target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

pub(in super::super) fn arm_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        0x0800_0000,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Arm,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        ARM_GAME_PAK_TARGET_CYCLE_COUNT,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn arm_rom0_to_rom1_branch_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    rom0_to_rom1_single_control_transfer_prefetch_expectation(
        ARM_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 4, value: 4 },
    )
}

pub(in super::super) fn arm_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    rom0_to_rom1_single_control_transfer_prefetch_expectation(
        ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_PREFETCH_SCENARIO,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        Some(RegisterExpectation {
            register_index: ARM_LINK_REGISTER_INDEX,
            value: ARM_ROM0_TO_ROM1_BRANCH_WITH_LINK_LINK_REGISTER_VALUE,
        }),
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super) fn arm_rom0_to_rom1_register_move_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    rom0_to_rom1_single_control_transfer_prefetch_expectation(
        ARM_ROM0_TO_ROM1_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 6, value: 6 },
    )
}

pub(in super::super) fn arm_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    rom0_to_rom1_single_control_transfer_prefetch_expectation(
        ARM_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_THUMB_PREFETCH_SCENARIO,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        Some(ArmExecutionMode::Thumb),
        None,
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super) fn thumb_rom0_to_rom1_branch_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    thumb_rom0_to_rom1_single_control_transfer_prefetch_expectation(
        THUMB_ROM0_TO_ROM1_BRANCH_PREFETCH_SCENARIO,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 5, value: 5 },
    )
}

pub(in super::super) fn thumb_rom0_to_rom1_high_register_move_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    thumb_rom0_to_rom1_single_control_transfer_prefetch_expectation(
        THUMB_ROM0_TO_ROM1_HIGH_REGISTER_MOVE_PROGRAM_COUNTER_PREFETCH_SCENARIO,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        None,
        None,
        RegisterExpectation { register_index: 6, value: 6 },
    )
}

pub(in super::super) fn thumb_rom0_to_rom1_branch_exchange_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    thumb_rom0_to_rom1_single_control_transfer_prefetch_expectation(
        THUMB_ROM0_TO_ROM1_BRANCH_EXCHANGE_TO_ARM_PREFETCH_SCENARIO,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        Some(ArmExecutionMode::Arm),
        None,
        RegisterExpectation { register_index: 4, value: 4 },
    )
}

pub(in super::super) fn arm_special_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        0x0800_0000,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_TARGET_CYCLE_COUNT,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn arm_rom0_to_rom1_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Arm,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn arm_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Arm,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        ARM_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn arm_rom0_to_rom1_special_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Arm,
        ARM_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        ARM_SPECIAL_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn thumb_pop_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Thumb,
        0x0800_0000,
        THUMB_POP_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        THUMB_POP_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_TARGET_CYCLE_COUNT,
        THUMB_POP_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn thumb_rom0_to_rom1_pop_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        THUMB_POP_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        THUMB_POP_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn thumb_rom0_to_rom1_empty_load_multiple_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    block_transfer_program_counter_control_transfer_prefetch_expectation(
        ArmExecutionMode::Thumb,
        THUMB_ROM0_TO_ROM1_BLOCK_TRANSFER_INSTRUCTION_ADDRESS,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        ArmExecutionMode::Thumb,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_POST_CONTROL_TRANSFER_REGISTER_EXPECTATIONS,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        THUMB_POP_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        THUMB_EMPTY_LOAD_MULTIPLE_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn arm_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    status_restoring_program_counter_control_transfer_prefetch_expectation(
        ARM_STATUS_RESTORING_REGISTER_MOVE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_TARGET_CYCLE_COUNT,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn arm_rom0_to_rom1_status_restoring_register_move_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    status_restoring_program_counter_control_transfer_prefetch_expectation(
        ARM_STATUS_RESTORING_REGISTER_MOVE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn arm_rom0_to_rom1_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    status_restoring_program_counter_control_transfer_prefetch_expectation(
        ARM_STATUS_RESTORING_IMMEDIATE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        0x0000_0000,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        1,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn arm_status_restoring_immediate_program_counter_control_transfer_prefetch_expectation(
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    status_restoring_program_counter_control_transfer_prefetch_expectation(
        ARM_STATUS_RESTORING_IMMEDIATE_PROGRAM_COUNTER_OPCODE_BITS,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        0x0000_0000,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_OPCODE_BITS,
        1,
        STATUS_RESTORING_PROGRAM_COUNTER_TARGET_REGISTER_EXPECTATION,
    )
}

pub(in super::super) fn thumb_branch_with_link_control_transfer_prefetch_expectation(
    baseline_branch_prefix_cycles: u32,
    prefetched_branch_prefix_cycles: u32,
    baseline_branch_suffix_cycles: u32,
    prefetched_branch_suffix_cycles: u32,
) -> ThumbBranchWithLinkControlTransferPrefetchExpectation {
    ThumbBranchWithLinkControlTransferPrefetchExpectation {
        branch_prefix_opcode_bits: THUMB_BRANCH_WITH_LINK_BRANCH_PREFIX_OPCODE_BITS,
        baseline_branch_prefix_cycles,
        prefetched_branch_prefix_cycles,
        branch_prefix_link_register_value: THUMB_BRANCH_WITH_LINK_BRANCH_PREFIX_LINK_REGISTER_VALUE,
        branch_suffix_opcode_bits: THUMB_BRANCH_WITH_LINK_BRANCH_SUFFIX_OPCODE_BITS,
        baseline_branch_suffix_cycles,
        prefetched_branch_suffix_cycles,
        branch_suffix_link_register_value: THUMB_BRANCH_WITH_LINK_BRANCH_SUFFIX_LINK_REGISTER_VALUE,
        target_instruction_address: GAME_PAK_PREFETCH_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits: THUMB_BRANCH_WITH_LINK_TARGET_OPCODE_BITS,
        target_cycle_count: THUMB_GAME_PAK_TARGET_CYCLE_COUNT,
        target_register_expectation: THUMB_BRANCH_WITH_LINK_TARGET_REGISTER_EXPECTATION,
    }
}

pub(in super::super) fn thumb_rom0_to_rom1_branch_with_link_control_transfer_prefetch_expectation(
    baseline_branch_prefix_cycles: u32,
    prefetched_branch_prefix_cycles: u32,
    baseline_branch_suffix_cycles: u32,
    prefetched_branch_suffix_cycles: u32,
) -> ThumbBranchWithLinkControlTransferPrefetchExpectation {
    ThumbBranchWithLinkControlTransferPrefetchExpectation {
        branch_prefix_opcode_bits: THUMB_BRANCH_WITH_LINK_BRANCH_PREFIX_OPCODE_BITS,
        baseline_branch_prefix_cycles,
        prefetched_branch_prefix_cycles,
        branch_prefix_link_register_value: THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_PREFIX_LINK_REGISTER_VALUE,
        branch_suffix_opcode_bits: THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_SUFFIX_OPCODE_BITS,
        baseline_branch_suffix_cycles,
        prefetched_branch_suffix_cycles,
        branch_suffix_link_register_value: THUMB_ROM0_TO_ROM1_BRANCH_WITH_LINK_BRANCH_SUFFIX_LINK_REGISTER_VALUE,
        target_instruction_address: GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits: THUMB_BRANCH_WITH_LINK_TARGET_OPCODE_BITS,
        target_cycle_count: THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT,
        target_register_expectation: THUMB_BRANCH_WITH_LINK_TARGET_REGISTER_EXPECTATION,
    }
}

#[derive(Clone, Copy)]
pub(in super::super) enum ArmProgramCounterLoadWriteback {
    Disabled,
    Enabled,
}

#[derive(Clone, Copy)]
pub(in super::super) struct ArmProgramCounterLoadPrefetchScenario {
    pub region: ArmProgramCounterLoadPrefetchRegion,
    pub target: ArmProgramCounterLoadPrefetchTarget,
    pub opcode_bits: u32,
    pub writeback: ArmProgramCounterLoadWriteback,
}

#[derive(Clone, Copy)]
pub(in super::super) enum ArmProgramCounterLoadPrefetchRegion {
    NonRom,
    Rom0ToRom1,
}

#[derive(Clone, Copy)]
pub(in super::super) enum ArmProgramCounterLoadPrefetchTarget {
    GamePak,
    Bios,
}

#[derive(Clone, Copy)]
pub(in super::super) struct RegisterExpectation {
    pub register_index: usize,
    pub value: u32,
}

#[derive(Clone, Copy)]
pub(in super::super) struct SingleControlTransferPrefetchExpectation {
    pub source_execution_mode: ArmExecutionMode,
    pub source_opcode_bits: u32,
    pub source_register_expectation: RegisterExpectation,
    pub control_transfer_execution_mode: ArmExecutionMode,
    pub control_transfer_instruction_address: u32,
    pub control_transfer_opcode_bits: u32,
    pub baseline_control_transfer_cycles: u32,
    pub prefetched_control_transfer_cycles: u32,
    pub post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    pub post_control_transfer_register_expectation: Option<RegisterExpectation>,
    pub target_execution_mode: ArmExecutionMode,
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(in super::super) struct RomBoundarySingleControlTransferPrefetchExpectation {
    pub control_transfer_execution_mode: ArmExecutionMode,
    pub control_transfer_instruction_address: u32,
    pub control_transfer_opcode_bits: u32,
    pub baseline_control_transfer_cycles: u32,
    pub prefetched_control_transfer_cycles: u32,
    pub post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    pub post_control_transfer_register_expectation: Option<RegisterExpectation>,
    pub target_execution_mode: ArmExecutionMode,
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(in super::super) struct StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    pub control_transfer_opcode_bits: u32,
    pub baseline_control_transfer_cycles: u32,
    pub prefetched_control_transfer_cycles: u32,
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(in super::super) struct BlockTransferProgramCounterControlTransferPrefetchExpectation<'expectation> {
    pub instruction_execution_mode: ArmExecutionMode,
    pub instruction_address: u32,
    pub opcode_bits: u32,
    pub baseline_control_transfer_cycles: u32,
    pub prefetched_control_transfer_cycles: u32,
    pub post_control_transfer_execution_mode: ArmExecutionMode,
    pub post_control_transfer_register_expectations: &'expectation [(usize, u32)],
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(in super::super) struct ThumbBranchWithLinkControlTransferPrefetchExpectation {
    pub branch_prefix_opcode_bits: u32,
    pub baseline_branch_prefix_cycles: u32,
    pub prefetched_branch_prefix_cycles: u32,
    pub branch_prefix_link_register_value: u32,
    pub branch_suffix_opcode_bits: u32,
    pub baseline_branch_suffix_cycles: u32,
    pub prefetched_branch_suffix_cycles: u32,
    pub branch_suffix_link_register_value: u32,
    pub target_instruction_address: u32,
    pub target_opcode_bits: u32,
    pub target_cycle_count: u32,
    pub target_register_expectation: RegisterExpectation,
}

#[derive(Clone, Copy)]
pub(in super::super) struct ExceptionPrefetchExpectation {
    pub exception_opcode_bits: u32,
    pub vector_instruction_address: u32,
    pub vector_opcode_bits: u32,
    pub target_register_expectation: RegisterExpectation,
    pub expected_privilege_mode: ArmPrivilegeMode,
}

fn single_control_transfer_target_expectation(target_opcode: GamePakPrefetchTargetOpcode) -> (ArmExecutionMode, u32, u32) {
    match target_opcode {
        GamePakPrefetchTargetOpcode::Arm(opcode_bits) => (ArmExecutionMode::Arm, opcode_bits, ARM_GAME_PAK_TARGET_CYCLE_COUNT),
        GamePakPrefetchTargetOpcode::Thumb(opcode_bits) => (ArmExecutionMode::Thumb, u32::from(opcode_bits), THUMB_GAME_PAK_TARGET_CYCLE_COUNT),
    }
}

fn arm_program_counter_load_prefetch_scenario(
    region: ArmProgramCounterLoadPrefetchRegion,
    target: ArmProgramCounterLoadPrefetchTarget,
    opcode_bits: u32,
    writeback: ArmProgramCounterLoadWriteback,
) -> ArmProgramCounterLoadPrefetchScenario {
    ArmProgramCounterLoadPrefetchScenario {
        region,
        target,
        opcode_bits,
        writeback,
    }
}

fn arm_program_counter_load_opcode(
    base_opcode_bits: u32,
    writeback_opcode_bits: u32,
    writeback: ArmProgramCounterLoadWriteback,
) -> u32 {
    match writeback {
        ArmProgramCounterLoadWriteback::Disabled => base_opcode_bits,
        ArmProgramCounterLoadWriteback::Enabled => writeback_opcode_bits,
    }
}

fn rom0_to_rom1_single_control_transfer_target_expectation(target_opcode: GamePakPrefetchTargetOpcode) -> (ArmExecutionMode, u32, u32) {
    match target_opcode {
        GamePakPrefetchTargetOpcode::Arm(opcode_bits) => (ArmExecutionMode::Arm, opcode_bits, ARM_GAME_PAK_ROM1_TARGET_CYCLE_COUNT),
        GamePakPrefetchTargetOpcode::Thumb(opcode_bits) => (ArmExecutionMode::Thumb, u32::from(opcode_bits), THUMB_GAME_PAK_ROM1_TARGET_CYCLE_COUNT),
    }
}

fn block_transfer_program_counter_control_transfer_prefetch_expectation(
    instruction_execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: ArmExecutionMode,
    post_control_transfer_register_expectations: &'static [(usize, u32)],
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_expectation: RegisterExpectation,
) -> BlockTransferProgramCounterControlTransferPrefetchExpectation<'static> {
    BlockTransferProgramCounterControlTransferPrefetchExpectation {
        instruction_execution_mode,
        instruction_address,
        opcode_bits,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectations,
        target_instruction_address,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

fn rom0_to_rom1_single_control_transfer_prefetch_expectation(
    scenario: ArmGamePakPrefetchControlTransferScenario<'_>,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_register_expectation: RegisterExpectation,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    let (target_execution_mode, target_opcode_bits, target_cycle_count) = rom0_to_rom1_single_control_transfer_target_expectation(scenario.target_opcode);

    RomBoundarySingleControlTransferPrefetchExpectation {
        control_transfer_execution_mode: ArmExecutionMode::Arm,
        control_transfer_instruction_address: ARM_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        control_transfer_opcode_bits: scenario.control_transfer_opcode,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectation,
        target_execution_mode,
        target_instruction_address: GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

fn thumb_rom0_to_rom1_single_control_transfer_prefetch_expectation(
    scenario: ThumbGamePakPrefetchControlTransferScenario<'_>,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    post_control_transfer_execution_mode: Option<ArmExecutionMode>,
    post_control_transfer_register_expectation: Option<RegisterExpectation>,
    target_register_expectation: RegisterExpectation,
) -> RomBoundarySingleControlTransferPrefetchExpectation {
    assert_eq!(scenario.control_transfer_opcodes.len(), 1);

    let (target_execution_mode, target_opcode_bits, target_cycle_count) = rom0_to_rom1_single_control_transfer_target_expectation(scenario.target_opcode);

    RomBoundarySingleControlTransferPrefetchExpectation {
        control_transfer_execution_mode: ArmExecutionMode::Thumb,
        control_transfer_instruction_address: THUMB_ROM0_TO_ROM1_SINGLE_CONTROL_TRANSFER_INSTRUCTION_ADDRESS,
        control_transfer_opcode_bits: u32::from(scenario.control_transfer_opcodes[0]),
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        post_control_transfer_execution_mode,
        post_control_transfer_register_expectation,
        target_execution_mode,
        target_instruction_address: GAME_PAK_PREFETCH_ROM1_TARGET_INSTRUCTION_ADDRESS,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}

fn status_restoring_program_counter_control_transfer_prefetch_expectation(
    control_transfer_opcode_bits: u32,
    baseline_control_transfer_cycles: u32,
    prefetched_control_transfer_cycles: u32,
    target_instruction_address: u32,
    target_opcode_bits: u32,
    target_cycle_count: u32,
    target_register_expectation: RegisterExpectation,
) -> StatusRestoringProgramCounterControlTransferPrefetchExpectation {
    StatusRestoringProgramCounterControlTransferPrefetchExpectation {
        control_transfer_opcode_bits,
        baseline_control_transfer_cycles,
        prefetched_control_transfer_cycles,
        target_instruction_address,
        target_opcode_bits,
        target_cycle_count,
        target_register_expectation,
    }
}
