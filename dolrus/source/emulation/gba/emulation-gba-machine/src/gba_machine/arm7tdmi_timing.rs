mod access_cycles;
mod arm_opcode_condition;
mod game_pak_prefetch;
mod instruction_cycle_counter;
mod multiply_wait_cycles;
mod recorded_access;
mod shift_wait_cycles;

pub(crate) use access_cycles::{
    GbaMachineArm7tdmiAccessKind, GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiAccessSource, GbaMachineArm7tdmiInstructionFetchTimingPlan,
    GbaMachineArm7tdmiTimingSurface, access_cycle_count_for_register_bank,
};
pub(crate) use game_pak_prefetch::GbaMachineArm7tdmiGamePakPrefetchState;
pub(crate) use instruction_cycle_counter::{
    GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionCycleCounter, GbaMachineArm7tdmiInstructionTimingOutcome,
    direct_safe_load_block_transfer_materialized_instruction_timing_outcome, direct_safe_load_materialized_instruction_timing_outcome,
    direct_safe_store_block_transfer_materialized_instruction_timing_outcome, direct_safe_store_materialized_instruction_timing_outcome,
    register_only_materialized_instruction_timing_outcome,
};
pub(crate) use multiply_wait_cycles::{arm_instruction_multiply_wait_cycle_count, thumb_instruction_multiply_wait_cycle_count};
pub(crate) use shift_wait_cycles::{arm_instruction_register_shift_wait_cycle_count, thumb_instruction_register_shift_wait_cycle_count};
