mod access_cycles;
mod game_pak_prefetch;
mod instruction_cycle_counter;
mod multiply_wait_cycles;
mod recorded_access;

pub(crate) use game_pak_prefetch::GbaMachineArm7tdmiGamePakPrefetchState;
pub(crate) use instruction_cycle_counter::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionCycleCounter, GbaMachineArm7tdmiInstructionTimingOutcome,
};
pub(crate) use multiply_wait_cycles::{arm_instruction_multiply_wait_cycle_count, thumb_instruction_multiply_wait_cycle_count};
