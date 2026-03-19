use super::prefetch_expectation_types::{
    ArmProgramCounterLoadPrefetchRegion, ArmProgramCounterLoadPrefetchScenario, ArmProgramCounterLoadPrefetchTarget, ArmProgramCounterLoadWriteback,
};

const ARM_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_OPCODE_BITS: u32 = 0xE590_F000;
const ARM_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS: u32 = 0xE5B0_F004;
const ARM_HALFWORD_PROGRAM_COUNTER_LOAD_OPCODE_BITS: u32 = 0xE1D0_F0B0;
const ARM_HALFWORD_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS: u32 = 0xE1F0_F0B4;
const ARM_SIGNED_BYTE_PROGRAM_COUNTER_LOAD_OPCODE_BITS: u32 = 0xE1D0_F0D0;
const ARM_SIGNED_BYTE_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS: u32 = 0xE1F0_F0D4;
const ARM_SIGNED_HALFWORD_PROGRAM_COUNTER_LOAD_OPCODE_BITS: u32 = 0xE1D0_F0F0;
const ARM_SIGNED_HALFWORD_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS: u32 = 0xE1F0_F0F4;

pub(in super::super::super) fn arm_single_data_transfer_program_counter_load_prefetch_scenario(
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

pub(in super::super::super) fn arm_halfword_program_counter_load_prefetch_scenario(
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

pub(in super::super::super) fn arm_signed_byte_program_counter_load_prefetch_scenario(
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

pub(in super::super::super) fn arm_signed_halfword_program_counter_load_prefetch_scenario(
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

pub(in super::super::super) fn arm_rom0_to_rom1_single_data_transfer_program_counter_load_prefetch_scenario(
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

pub(in super::super::super) fn arm_rom0_to_rom1_halfword_program_counter_load_prefetch_scenario(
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

pub(in super::super::super) fn arm_rom0_to_rom1_signed_byte_program_counter_load_prefetch_scenario(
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

pub(in super::super::super) fn arm_rom0_to_rom1_signed_halfword_program_counter_load_prefetch_scenario(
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

pub(in super::super::super) fn arm_rom1_to_rom2_single_data_transfer_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::Rom1ToRom2,
        ArmProgramCounterLoadPrefetchTarget::GamePak,
        arm_program_counter_load_opcode(
            ARM_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_SINGLE_DATA_TRANSFER_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_halfword_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::Rom1ToRom2,
        ArmProgramCounterLoadPrefetchTarget::Bios,
        arm_program_counter_load_opcode(
            ARM_HALFWORD_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_HALFWORD_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_signed_byte_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::Rom1ToRom2,
        ArmProgramCounterLoadPrefetchTarget::Bios,
        arm_program_counter_load_opcode(
            ARM_SIGNED_BYTE_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_SIGNED_BYTE_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
}

pub(in super::super::super) fn arm_rom1_to_rom2_signed_halfword_program_counter_load_prefetch_scenario(
    writeback: ArmProgramCounterLoadWriteback
) -> ArmProgramCounterLoadPrefetchScenario {
    arm_program_counter_load_prefetch_scenario(
        ArmProgramCounterLoadPrefetchRegion::Rom1ToRom2,
        ArmProgramCounterLoadPrefetchTarget::Bios,
        arm_program_counter_load_opcode(
            ARM_SIGNED_HALFWORD_PROGRAM_COUNTER_LOAD_OPCODE_BITS,
            ARM_SIGNED_HALFWORD_PROGRAM_COUNTER_LOAD_WRITEBACK_OPCODE_BITS,
            writeback,
        ),
        writeback,
    )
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
