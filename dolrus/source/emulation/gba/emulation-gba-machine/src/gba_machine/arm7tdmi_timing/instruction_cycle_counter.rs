use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
#[cfg(test)]
use emulation_gba_io::GbaIoRegisterBank;

use super::{
    access_cycles::{
        GbaMachineArm7tdmiAccessKind, GbaMachineArm7tdmiAccessRegion, GbaMachineArm7tdmiAccessSource, GbaMachineArm7tdmiInstructionFetchTimingPlan,
        GbaMachineArm7tdmiTimingSurface, access_cycle_count_for_region, base_access_cycle_count, game_pak_prefetch_capacity_halfword_count,
        instruction_fetch_access_cycle_count, instruction_fetch_access_cycle_count_for_region, instruction_fetch_access_width,
        instruction_fetch_halfword_count, instruction_fetch_waitstate_cycle_count_for_region,
    },
    game_pak_prefetch::GbaMachineArm7tdmiGamePakPrefetchState,
    recorded_access::GbaMachineArm7tdmiRecordedAccess,
};

#[cfg(test)]
use super::access_cycles::{
    access_cycle_count_for_register_bank, instruction_fetch_access_cycle_count_for_register_bank, instruction_fetch_waitstate_cycle_count_for_register_bank,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiFetchKind {
    NonSequential,
    Sequential,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiInstructionTimingOutcome {
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    total_cycle_count: u32,
}

impl GbaMachineArm7tdmiInstructionTimingOutcome {
    pub(crate) const fn new(
        total_cycle_count: u32,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    ) -> Self {
        Self {
            game_pak_prefetch_state,
            total_cycle_count,
        }
    }

    pub(crate) const fn game_pak_prefetch_state(self) -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
        self.game_pak_prefetch_state
    }

    pub(crate) const fn total_cycle_count(self) -> u32 {
        self.total_cycle_count
    }
}

pub(crate) fn register_only_materialized_instruction_timing_outcome(
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    wait_cycle_count: u32,
) -> Result<GbaMachineArm7tdmiInstructionTimingOutcome, DolrusError> {
    let fetch_access_kind = match fetch_kind {
        GbaMachineArm7tdmiFetchKind::NonSequential => GbaMachineArm7tdmiAccessKind::NonSequential,
        GbaMachineArm7tdmiFetchKind::Sequential => GbaMachineArm7tdmiAccessKind::Sequential,
    };
    let fetch_cycle_counts = timing_surface.instruction_fetch_cycle_counts(instruction_fetch_timing_plan);
    let nonsequential_fetch_cycle_count = fetch_cycle_counts.nonsequential();
    let sequential_fetch_cycle_count = fetch_cycle_counts.sequential();
    let current_fetch_cycle_count = match fetch_access_kind {
        GbaMachineArm7tdmiAccessKind::NonSequential => nonsequential_fetch_cycle_count,
        GbaMachineArm7tdmiAccessKind::Sequential => sequential_fetch_cycle_count,
    };
    let mut next_game_pak_prefetch_state = game_pak_prefetch_state;
    let prefetched_fetch_cycle_credit = consume_register_only_prefetched_fetch_cycle_credit(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        timing_surface,
        &mut next_game_pak_prefetch_state,
    );
    let mut total_cycle_count = current_fetch_cycle_count
        .checked_sub(prefetched_fetch_cycle_credit)
        .ok_or_else(|| DolrusError::new("GBA ARM7TDMI prefetched fetch credit exceeded the fetch cycle count"))?;
    let can_convert_nonsequential_fetch_to_sequential = prefetched_fetch_cycle_credit == 0
        && fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential
        && instruction_fetch_timing_plan
            .access_region()
            .game_pak_waitstate_slot()
            .is_some();

    if wait_cycle_count != 0 {
        total_cycle_count = total_cycle_count
            .checked_add(wait_cycle_count)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count overflowed"))?;
        record_compact_game_pak_prefetch_overlap_from_wait_cycles(
            instruction_address,
            instruction_fetch_timing_plan.access_region(),
            instruction_fetch_timing_plan.instruction_width_bytes(),
            timing_surface,
            wait_cycle_count,
            can_convert_nonsequential_fetch_to_sequential,
            nonsequential_fetch_cycle_count,
            sequential_fetch_cycle_count,
            &mut total_cycle_count,
            &mut next_game_pak_prefetch_state,
        )?;
    }

    Ok(GbaMachineArm7tdmiInstructionTimingOutcome::new(total_cycle_count, next_game_pak_prefetch_state))
}

pub(crate) fn direct_safe_load_materialized_instruction_timing_outcome(
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    instruction_access_width: Arm7tdmiMemoryAccessWidth,
    data_address: u32,
    data_access_width: Arm7tdmiMemoryAccessWidth,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
) -> Result<GbaMachineArm7tdmiInstructionTimingOutcome, DolrusError> {
    direct_safe_materialized_instruction_timing_outcome(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        instruction_access_width,
        data_address,
        data_access_width,
        GbaMachineArm7tdmiAccessSource::DataLoad,
        game_pak_prefetch_state,
        timing_surface,
    )
}

pub(crate) fn direct_safe_store_materialized_instruction_timing_outcome(
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    instruction_access_width: Arm7tdmiMemoryAccessWidth,
    data_address: u32,
    data_access_width: Arm7tdmiMemoryAccessWidth,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
) -> Result<GbaMachineArm7tdmiInstructionTimingOutcome, DolrusError> {
    direct_safe_materialized_instruction_timing_outcome(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        instruction_access_width,
        data_address,
        data_access_width,
        GbaMachineArm7tdmiAccessSource::DataStore,
        game_pak_prefetch_state,
        timing_surface,
    )
}

pub(crate) fn direct_safe_load_block_transfer_materialized_instruction_timing_outcome(
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    instruction_access_width: Arm7tdmiMemoryAccessWidth,
    data_address: u32,
    transfer_word_count: u8,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
) -> Result<GbaMachineArm7tdmiInstructionTimingOutcome, DolrusError> {
    direct_safe_block_transfer_materialized_instruction_timing_outcome(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        instruction_access_width,
        data_address,
        transfer_word_count,
        true,
        GbaMachineArm7tdmiAccessSource::DataLoad,
        game_pak_prefetch_state,
        timing_surface,
    )
}

pub(crate) fn direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    instruction_access_width: Arm7tdmiMemoryAccessWidth,
    data_address: u32,
    transfer_word_count: u8,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
) -> Result<GbaMachineArm7tdmiInstructionTimingOutcome, DolrusError> {
    direct_safe_block_transfer_materialized_instruction_timing_outcome(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        instruction_access_width,
        data_address,
        transfer_word_count,
        false,
        GbaMachineArm7tdmiAccessSource::DataStore,
        game_pak_prefetch_state,
        timing_surface,
    )
}

pub(crate) fn direct_safe_load_single_word_block_transfer_materialized_instruction_timing_outcome(
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    instruction_access_width: Arm7tdmiMemoryAccessWidth,
    data_address: u32,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
) -> Result<GbaMachineArm7tdmiInstructionTimingOutcome, DolrusError> {
    if single_word_block_transfer_uses_direct_access_timing(timing_surface, data_address, GbaMachineArm7tdmiAccessSource::DataLoad) {
        return direct_safe_load_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            instruction_access_width,
            data_address,
            Arm7tdmiMemoryAccessWidth::Word,
            game_pak_prefetch_state,
            timing_surface,
        );
    }

    direct_safe_load_block_transfer_materialized_instruction_timing_outcome(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        instruction_access_width,
        data_address,
        1,
        game_pak_prefetch_state,
        timing_surface,
    )
}

pub(crate) fn direct_safe_store_single_word_block_transfer_materialized_instruction_timing_outcome(
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    instruction_access_width: Arm7tdmiMemoryAccessWidth,
    data_address: u32,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
) -> Result<GbaMachineArm7tdmiInstructionTimingOutcome, DolrusError> {
    if single_word_block_transfer_uses_direct_access_timing(timing_surface, data_address, GbaMachineArm7tdmiAccessSource::DataStore) {
        return direct_safe_store_materialized_instruction_timing_outcome(
            fetch_kind,
            instruction_address,
            instruction_fetch_timing_plan,
            instruction_access_width,
            data_address,
            Arm7tdmiMemoryAccessWidth::Word,
            game_pak_prefetch_state,
            timing_surface,
        );
    }

    direct_safe_store_block_transfer_materialized_instruction_timing_outcome(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        instruction_access_width,
        data_address,
        1,
        game_pak_prefetch_state,
        timing_surface,
    )
}

fn single_word_block_transfer_uses_direct_access_timing(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    data_address: u32,
    data_access_source: GbaMachineArm7tdmiAccessSource,
) -> bool {
    let data_access_region = GbaMachineArm7tdmiAccessRegion::from_address(data_address);
    access_cycle_count_for_region(
        timing_surface,
        data_access_region,
        Arm7tdmiMemoryAccessWidth::Word,
        data_access_source,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    ) == access_cycle_count_for_region(
        timing_surface,
        data_access_region,
        Arm7tdmiMemoryAccessWidth::Word,
        data_access_source,
        GbaMachineArm7tdmiAccessKind::Sequential,
    )
}

fn direct_safe_block_transfer_materialized_instruction_timing_outcome(
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    instruction_access_width: Arm7tdmiMemoryAccessWidth,
    data_address: u32,
    transfer_word_count: u8,
    load_operation: bool,
    data_access_source: GbaMachineArm7tdmiAccessSource,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
) -> Result<GbaMachineArm7tdmiInstructionTimingOutcome, DolrusError> {
    let fetch_access_kind = match fetch_kind {
        GbaMachineArm7tdmiFetchKind::NonSequential => GbaMachineArm7tdmiAccessKind::NonSequential,
        GbaMachineArm7tdmiFetchKind::Sequential => GbaMachineArm7tdmiAccessKind::Sequential,
    };
    let fetch_cycle_counts = timing_surface.instruction_fetch_cycle_counts(instruction_fetch_timing_plan);
    let nonsequential_fetch_cycle_count = fetch_cycle_counts.nonsequential();
    let sequential_fetch_cycle_count = fetch_cycle_counts.sequential();
    let current_fetch_cycle_count = match fetch_access_kind {
        GbaMachineArm7tdmiAccessKind::NonSequential => nonsequential_fetch_cycle_count,
        GbaMachineArm7tdmiAccessKind::Sequential => sequential_fetch_cycle_count,
    };
    let mut next_game_pak_prefetch_state = game_pak_prefetch_state;
    let prefetched_fetch_cycle_credit = consume_register_only_prefetched_fetch_cycle_credit(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        timing_surface,
        &mut next_game_pak_prefetch_state,
    );
    let mut total_cycle_count = current_fetch_cycle_count
        .checked_sub(prefetched_fetch_cycle_credit)
        .ok_or_else(|| DolrusError::new("GBA ARM7TDMI prefetched fetch credit exceeded the fetch cycle count"))?;
    let can_convert_nonsequential_fetch_to_sequential = prefetched_fetch_cycle_credit == 0
        && fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential
        && instruction_fetch_timing_plan
            .access_region()
            .game_pak_waitstate_slot()
            .is_some();

    let data_access_region = GbaMachineArm7tdmiAccessRegion::from_address(data_address);
    let nonsequential_access_cycle_count = access_cycle_count_for_region(
        timing_surface,
        data_access_region,
        Arm7tdmiMemoryAccessWidth::Word,
        data_access_source,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    );
    let sequential_access_cycle_count = access_cycle_count_for_region(
        timing_surface,
        data_access_region,
        Arm7tdmiMemoryAccessWidth::Word,
        data_access_source,
        GbaMachineArm7tdmiAccessKind::Sequential,
    );
    let data_access_cycle_count = block_data_transfer_body_cycle_count(
        nonsequential_access_cycle_count,
        sequential_access_cycle_count,
        u32::from(transfer_word_count),
        load_operation,
    );
    total_cycle_count = total_cycle_count
        .checked_add(data_access_cycle_count)
        .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count overflowed"))?;
    if data_access_region.allows_game_pak_prefetch_overlap() {
        record_compact_game_pak_prefetch_overlap_from_wait_cycles(
            instruction_address,
            instruction_fetch_timing_plan.access_region(),
            instruction_fetch_timing_plan.instruction_width_bytes(),
            timing_surface,
            data_access_cycle_count,
            can_convert_nonsequential_fetch_to_sequential,
            nonsequential_fetch_cycle_count,
            sequential_fetch_cycle_count,
            &mut total_cycle_count,
            &mut next_game_pak_prefetch_state,
        )?;
    }

    let fetch_penalty_cycle_count = instruction_fetch_waitstate_cycle_count_for_region(
        timing_surface,
        data_access_region,
        instruction_access_width,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    )
    .saturating_sub(instruction_fetch_waitstate_cycle_count_for_region(
        timing_surface,
        data_access_region,
        instruction_access_width,
        GbaMachineArm7tdmiAccessKind::Sequential,
    ));
    total_cycle_count = total_cycle_count
        .checked_add(fetch_penalty_cycle_count)
        .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count overflowed"))?;

    Ok(GbaMachineArm7tdmiInstructionTimingOutcome::new(total_cycle_count, next_game_pak_prefetch_state))
}

fn direct_safe_materialized_instruction_timing_outcome(
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    instruction_access_width: Arm7tdmiMemoryAccessWidth,
    data_address: u32,
    data_access_width: Arm7tdmiMemoryAccessWidth,
    data_access_source: GbaMachineArm7tdmiAccessSource,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
) -> Result<GbaMachineArm7tdmiInstructionTimingOutcome, DolrusError> {
    let fetch_access_kind = match fetch_kind {
        GbaMachineArm7tdmiFetchKind::NonSequential => GbaMachineArm7tdmiAccessKind::NonSequential,
        GbaMachineArm7tdmiFetchKind::Sequential => GbaMachineArm7tdmiAccessKind::Sequential,
    };
    let fetch_cycle_counts = timing_surface.instruction_fetch_cycle_counts(instruction_fetch_timing_plan);
    let nonsequential_fetch_cycle_count = fetch_cycle_counts.nonsequential();
    let sequential_fetch_cycle_count = fetch_cycle_counts.sequential();
    let current_fetch_cycle_count = match fetch_access_kind {
        GbaMachineArm7tdmiAccessKind::NonSequential => nonsequential_fetch_cycle_count,
        GbaMachineArm7tdmiAccessKind::Sequential => sequential_fetch_cycle_count,
    };
    let mut next_game_pak_prefetch_state = game_pak_prefetch_state;
    let prefetched_fetch_cycle_credit = consume_register_only_prefetched_fetch_cycle_credit(
        fetch_kind,
        instruction_address,
        instruction_fetch_timing_plan,
        timing_surface,
        &mut next_game_pak_prefetch_state,
    );
    let mut total_cycle_count = current_fetch_cycle_count
        .checked_sub(prefetched_fetch_cycle_credit)
        .ok_or_else(|| DolrusError::new("GBA ARM7TDMI prefetched fetch credit exceeded the fetch cycle count"))?;
    let can_convert_nonsequential_fetch_to_sequential = prefetched_fetch_cycle_credit == 0
        && fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential
        && instruction_fetch_timing_plan
            .access_region()
            .game_pak_waitstate_slot()
            .is_some();

    let data_access_region = GbaMachineArm7tdmiAccessRegion::from_address(data_address);
    let data_access_cycle_count = access_cycle_count_for_region(
        timing_surface,
        data_access_region,
        data_access_width,
        data_access_source,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    );
    total_cycle_count = total_cycle_count
        .checked_add(data_access_cycle_count)
        .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count overflowed"))?;
    if data_access_region.allows_game_pak_prefetch_overlap() {
        record_compact_game_pak_prefetch_overlap_from_wait_cycles(
            instruction_address,
            instruction_fetch_timing_plan.access_region(),
            instruction_fetch_timing_plan.instruction_width_bytes(),
            timing_surface,
            data_access_cycle_count,
            can_convert_nonsequential_fetch_to_sequential,
            nonsequential_fetch_cycle_count,
            sequential_fetch_cycle_count,
            &mut total_cycle_count,
            &mut next_game_pak_prefetch_state,
        )?;
    }

    let fetch_penalty_cycle_count = instruction_fetch_waitstate_cycle_count_for_region(
        timing_surface,
        data_access_region,
        instruction_access_width,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    )
    .saturating_sub(instruction_fetch_waitstate_cycle_count_for_region(
        timing_surface,
        data_access_region,
        instruction_access_width,
        GbaMachineArm7tdmiAccessKind::Sequential,
    ));
    total_cycle_count = total_cycle_count
        .checked_add(fetch_penalty_cycle_count)
        .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count overflowed"))?;

    Ok(GbaMachineArm7tdmiInstructionTimingOutcome::new(total_cycle_count, next_game_pak_prefetch_state))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiInstructionCycleCounter {
    block_transfer_prefetch_overlap_buffering: bool,
    current_execution_mode: ArmExecutionMode,
    current_instruction_access_width: Arm7tdmiMemoryAccessWidth,
    current_instruction_address: u32,
    current_instruction_region: GbaMachineArm7tdmiAccessRegion,
    current_instruction_nonsequential_fetch_cycle_count: u32,
    current_instruction_sequential_fetch_cycle_count: u32,
    current_instruction_fetch_can_convert_nonsequential_to_sequential: bool,
    data_access_cycle_count: u32,
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    first_data_access: Option<GbaMachineArm7tdmiRecordedAccess>,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    instruction_fetch_pending: bool,
    previous_data_access: Option<GbaMachineArm7tdmiRecordedAccess>,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    total_cycle_count: u32,
}

fn consume_register_only_prefetched_fetch_cycle_credit(
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    instruction_address: u32,
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    game_pak_prefetch_state: &mut Option<GbaMachineArm7tdmiGamePakPrefetchState>,
) -> u32 {
    if fetch_kind != GbaMachineArm7tdmiFetchKind::Sequential || !timing_surface.game_pak_prefetch_enabled() {
        *game_pak_prefetch_state = None;
        return 0;
    }

    if instruction_fetch_timing_plan
        .access_region()
        .game_pak_waitstate_slot()
        .is_none()
    {
        *game_pak_prefetch_state = None;
        return 0;
    }

    let Some(current_game_pak_prefetch_state) = *game_pak_prefetch_state else {
        return 0;
    };
    if !current_game_pak_prefetch_state.matches(instruction_address) {
        *game_pak_prefetch_state = None;
        return 0;
    }

    let consumed_halfword_count = current_game_pak_prefetch_state
        .prefetched_halfword_count()
        .min(instruction_fetch_timing_plan.instruction_fetch_halfword_count());
    let prefetched_fetch_cycle_credit = register_only_prefetched_fetch_cycle_credit(instruction_fetch_timing_plan, timing_surface, consumed_halfword_count);
    *game_pak_prefetch_state = current_game_pak_prefetch_state
        .consume_prefetched_halfwords_with_instruction_width(instruction_fetch_timing_plan.instruction_width_bytes(), consumed_halfword_count);

    prefetched_fetch_cycle_credit
}

fn record_compact_game_pak_prefetch_overlap_from_wait_cycles(
    instruction_address: u32,
    instruction_access_region: GbaMachineArm7tdmiAccessRegion,
    instruction_width_bytes: u32,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    overlap_cycle_count: u32,
    can_convert_nonsequential_fetch_to_sequential: bool,
    nonsequential_fetch_cycle_count: u32,
    sequential_fetch_cycle_count: u32,
    total_cycle_count: &mut u32,
    game_pak_prefetch_state: &mut Option<GbaMachineArm7tdmiGamePakPrefetchState>,
) -> Result<(), DolrusError> {
    if !timing_surface.waitstate_control().game_pak_prefetch_enabled() || instruction_access_region.game_pak_waitstate_slot().is_none() {
        *game_pak_prefetch_state = None;
        return Ok(());
    }

    if can_convert_nonsequential_fetch_to_sequential {
        let current_fetch_conversion_credit = nonsequential_fetch_cycle_count.saturating_sub(sequential_fetch_cycle_count);
        if current_fetch_conversion_credit != 0 {
            *total_cycle_count = total_cycle_count
                .checked_sub(current_fetch_conversion_credit)
                .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count underflowed while applying Game Pak prefetch overlap"))?;
        }
    }

    let next_instruction_address = instruction_address.wrapping_add(instruction_width_bytes);
    let current_prefetched_halfword_count = match game_pak_prefetch_state {
        Some(current_game_pak_prefetch_state) if current_game_pak_prefetch_state.matches(next_instruction_address) => {
            current_game_pak_prefetch_state.prefetched_halfword_count()
        }
        _ => 0,
    };
    let remaining_prefetch_capacity_halfword_count = game_pak_prefetch_capacity_halfword_count().saturating_sub(current_prefetched_halfword_count);
    if remaining_prefetch_capacity_halfword_count == 0 {
        return Ok(());
    }

    let first_additional_prefetched_halfword_address =
        next_instruction_address.wrapping_add(u32::from(current_prefetched_halfword_count) * Arm7tdmiMemoryAccessWidth::Halfword.byte_count());
    let overlap_progress = prefetch_overlap_progress(
        timing_surface,
        GbaMachineArm7tdmiAccessRegion::from_address(first_additional_prefetched_halfword_address),
        first_additional_prefetched_halfword_address,
        overlap_cycle_count,
        remaining_prefetch_capacity_halfword_count,
    )?;
    let additional_overlap_cycle_count = overlap_progress
        .required_overlap_cycle_count
        .saturating_sub(overlap_cycle_count);
    if additional_overlap_cycle_count != 0 {
        *total_cycle_count = total_cycle_count
            .checked_add(additional_overlap_cycle_count)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count overflowed"))?;
    }
    let prefetched_halfword_count = current_prefetched_halfword_count
        .saturating_add(overlap_progress.additional_prefetched_halfword_count)
        .min(game_pak_prefetch_capacity_halfword_count());
    *game_pak_prefetch_state = Some(GbaMachineArm7tdmiGamePakPrefetchState::new(next_instruction_address, prefetched_halfword_count));

    Ok(())
}

fn register_only_prefetched_fetch_cycle_credit(
    instruction_fetch_timing_plan: GbaMachineArm7tdmiInstructionFetchTimingPlan,
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    consumed_halfword_count: u8,
) -> u32 {
    if consumed_halfword_count == 0 {
        return 0;
    }

    let full_waitstate_cycle_count =
        timing_surface.instruction_fetch_waitstate_cycle_count_for_plan(instruction_fetch_timing_plan, GbaMachineArm7tdmiAccessKind::Sequential);
    if consumed_halfword_count >= instruction_fetch_timing_plan.instruction_fetch_halfword_count() {
        return full_waitstate_cycle_count;
    }

    let sequential_halfword_waitstate_cycle_count = timing_surface.instruction_fetch_waitstate_cycle_count_for_plan(
        instruction_fetch_timing_plan.with_access_width(Arm7tdmiMemoryAccessWidth::Halfword),
        GbaMachineArm7tdmiAccessKind::Sequential,
    );

    full_waitstate_cycle_count.saturating_sub(sequential_halfword_waitstate_cycle_count)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiDataAccessTimingRecord {
    access_cycle_count: u32,
    access_region: GbaMachineArm7tdmiAccessRegion,
}

impl GbaMachineArm7tdmiInstructionCycleCounter {
    #[cfg(test)]
    pub(crate) fn new(
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    ) -> Self {
        Self::new_with_timing_surface(
            fetch_kind,
            instruction_address,
            execution_mode,
            instruction_fetch_access_width(execution_mode),
            GbaMachineArm7tdmiAccessRegion::from_address(instruction_address),
            game_pak_prefetch_state,
            GbaMachineArm7tdmiTimingSurface::from_register_bank(&GbaIoRegisterBank::new()),
        )
    }

    pub(crate) fn new_with_timing_surface(
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        current_instruction_access_width: Arm7tdmiMemoryAccessWidth,
        current_instruction_region: GbaMachineArm7tdmiAccessRegion,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Self {
        Self {
            block_transfer_prefetch_overlap_buffering: false,
            current_execution_mode: execution_mode,
            current_instruction_access_width,
            current_instruction_address: instruction_address,
            current_instruction_region,
            current_instruction_nonsequential_fetch_cycle_count: instruction_fetch_access_cycle_count_for_region(
                timing_surface,
                current_instruction_region,
                current_instruction_access_width,
                GbaMachineArm7tdmiAccessKind::NonSequential,
            ),
            current_instruction_sequential_fetch_cycle_count: instruction_fetch_access_cycle_count_for_region(
                timing_surface,
                current_instruction_region,
                current_instruction_access_width,
                GbaMachineArm7tdmiAccessKind::Sequential,
            ),
            current_instruction_fetch_can_convert_nonsequential_to_sequential: false,
            data_access_cycle_count: 0,
            fetch_kind,
            first_data_access: None,
            game_pak_prefetch_state,
            instruction_fetch_pending: true,
            previous_data_access: None,
            timing_surface,
            total_cycle_count: 0,
        }
    }

    pub(crate) fn refresh_timing_surface(
        &mut self,
        timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) {
        self.timing_surface = timing_surface;
        self.current_instruction_nonsequential_fetch_cycle_count = instruction_fetch_access_cycle_count_for_region(
            self.timing_surface,
            self.current_instruction_region,
            self.current_instruction_access_width,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        );
        self.current_instruction_sequential_fetch_cycle_count = instruction_fetch_access_cycle_count_for_region(
            self.timing_surface,
            self.current_instruction_region,
            self.current_instruction_access_width,
            GbaMachineArm7tdmiAccessKind::Sequential,
        );
    }

    pub(crate) fn buffer_block_transfer_prefetch_overlap(&mut self) {
        self.block_transfer_prefetch_overlap_buffering = true;
    }

    pub(crate) fn record_current_instruction_fetch_with_current_timing_surface(&mut self) -> Result<(), DolrusError> {
        let access_kind = match self.fetch_kind {
            GbaMachineArm7tdmiFetchKind::NonSequential => GbaMachineArm7tdmiAccessKind::NonSequential,
            GbaMachineArm7tdmiFetchKind::Sequential => GbaMachineArm7tdmiAccessKind::Sequential,
        };
        let prefetch_cycle_credit = self.consume_game_pak_prefetched_fetch_cycle_credit_for_current_instruction();
        let access_cycle_count = self
            .current_instruction_fetch_cycle_count(access_kind)
            .checked_sub(prefetch_cycle_credit)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI prefetched fetch credit exceeded the fetch cycle count"))?;
        self.accumulate_cycle_count(access_cycle_count)?;
        self.instruction_fetch_pending = false;
        self.current_instruction_fetch_can_convert_nonsequential_to_sequential = prefetch_cycle_credit == 0
            && self.fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential
            && self
                .current_instruction_region
                .game_pak_waitstate_slot()
                .is_some();
        self.previous_data_access = None;

        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn record_instruction_fetch_with_current_timing_surface(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        if address == self.current_instruction_address && access_width == self.current_instruction_access_width {
            return self.record_current_instruction_fetch_with_current_timing_surface();
        }

        let access_kind = match self.fetch_kind {
            GbaMachineArm7tdmiFetchKind::NonSequential => GbaMachineArm7tdmiAccessKind::NonSequential,
            GbaMachineArm7tdmiFetchKind::Sequential => GbaMachineArm7tdmiAccessKind::Sequential,
        };
        let prefetch_cycle_credit = self.consume_game_pak_prefetched_fetch_cycle_credit(address, access_width);
        let access_cycle_count = instruction_fetch_access_cycle_count(self.timing_surface, address, access_width, access_kind)
            .checked_sub(prefetch_cycle_credit)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI prefetched fetch credit exceeded the fetch cycle count"))?;
        self.accumulate_cycle_count(access_cycle_count)?;
        self.instruction_fetch_pending = false;
        self.current_instruction_fetch_can_convert_nonsequential_to_sequential = false;
        self.previous_data_access = None;

        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn record_instruction_fetch(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        self.refresh_timing_surface(GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank));
        self.record_instruction_fetch_with_current_timing_surface(address, access_width)
    }

    pub(crate) fn record_data_load_with_current_timing_surface(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        self.record_data_access_with_current_timing_surface(address, access_width, GbaMachineArm7tdmiAccessSource::DataLoad)
    }

    #[cfg(test)]
    pub(crate) fn record_data_load(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        self.refresh_timing_surface(GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank));
        self.record_data_load_with_current_timing_surface(address, access_width)
    }

    pub(crate) fn record_data_store_with_current_timing_surface(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        let data_access = self.record_data_access_base_with_current_timing_surface(address, access_width, GbaMachineArm7tdmiAccessSource::DataStore)?;
        self.record_data_access_prefetch_overlap_with_current_timing_surface(data_access)
    }

    pub(crate) fn record_data_store_with_post_store_timing_surface(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        post_store_timing_surface: GbaMachineArm7tdmiTimingSurface,
    ) -> Result<(), DolrusError> {
        let data_access = self.record_data_access_base_with_current_timing_surface(address, access_width, GbaMachineArm7tdmiAccessSource::DataStore)?;
        self.refresh_timing_surface(post_store_timing_surface);
        self.record_data_access_prefetch_overlap_with_current_timing_surface(data_access)
    }

    #[cfg(test)]
    pub(crate) fn record_data_store(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        self.refresh_timing_surface(GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank));
        self.record_data_store_with_current_timing_surface(address, access_width)
    }

    #[cfg(test)]
    pub(crate) fn record_load(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        if self.instruction_fetch_pending {
            self.record_instruction_fetch(register_bank, address, access_width)
        } else {
            self.record_data_load(register_bank, address, access_width)
        }
    }

    #[cfg(test)]
    pub(crate) fn record_store(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        self.record_data_store(register_bank, address, access_width)
    }

    pub(crate) fn record_control_transfer_pipeline_refill_with_current_timing_surface(
        &mut self,
        target_instruction_address: u32,
        target_execution_mode: ArmExecutionMode,
    ) -> Result<(), DolrusError> {
        let access_width = instruction_fetch_access_width(target_execution_mode);
        let refill_cycle_count = instruction_fetch_access_cycle_count(
            self.timing_surface,
            target_instruction_address,
            access_width,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        )
        .checked_add(instruction_fetch_access_cycle_count(
            self.timing_surface,
            target_instruction_address.wrapping_add(access_width.byte_count()),
            access_width,
            GbaMachineArm7tdmiAccessKind::Sequential,
        ))
        .ok_or_else(|| DolrusError::new("GBA ARM7TDMI control-transfer pipeline refill cycle count overflowed"))?;

        self.accumulate_cycle_count(refill_cycle_count)?;
        self.instruction_fetch_pending = false;
        self.block_transfer_prefetch_overlap_buffering = false;
        self.current_instruction_fetch_can_convert_nonsequential_to_sequential = false;
        self.data_access_cycle_count = 0;
        self.first_data_access = None;
        self.game_pak_prefetch_state = None;
        self.previous_data_access = None;

        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn record_control_transfer_pipeline_refill(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        target_instruction_address: u32,
        target_execution_mode: ArmExecutionMode,
    ) -> Result<(), DolrusError> {
        self.refresh_timing_surface(GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank));
        self.record_control_transfer_pipeline_refill_with_current_timing_surface(target_instruction_address, target_execution_mode)
    }

    pub(crate) fn record_prefetchable_wait_cycles_with_current_timing_surface(
        &mut self,
        cycle_count: u32,
    ) -> Result<(), DolrusError> {
        self.accumulate_cycle_count(cycle_count)?;
        self.record_game_pak_prefetch_overlap_from_wait_cycles(cycle_count)?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn record_prefetchable_wait_cycles(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        cycle_count: u32,
    ) -> Result<(), DolrusError> {
        self.refresh_timing_surface(GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank));
        self.record_prefetchable_wait_cycles_with_current_timing_surface(cycle_count)
    }

    pub(crate) fn record_data_access_fetch_penalty_with_current_timing_surface(&mut self) -> Result<(), DolrusError> {
        let Some(previous_data_access) = self.previous_data_access else {
            return Ok(());
        };

        let fetch_penalty_cycle_count = instruction_fetch_waitstate_cycle_count_for_region(
            self.timing_surface,
            previous_data_access.access_region(),
            self.current_instruction_access_width,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        )
        .saturating_sub(instruction_fetch_waitstate_cycle_count_for_region(
            self.timing_surface,
            previous_data_access.access_region(),
            self.current_instruction_access_width,
            GbaMachineArm7tdmiAccessKind::Sequential,
        ));

        self.accumulate_cycle_count(fetch_penalty_cycle_count)
    }

    #[cfg(test)]
    pub(crate) fn record_data_access_fetch_penalty(
        &mut self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<(), DolrusError> {
        self.refresh_timing_surface(GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank));
        self.record_data_access_fetch_penalty_with_current_timing_surface()
    }

    pub(crate) fn record_block_data_transfer_timing_correction_with_current_timing_surface(
        &mut self,
        load_operation: bool,
        transfer_word_count: u8,
    ) -> Result<(), DolrusError> {
        let Some(first_data_access) = self.first_data_access else {
            return Ok(());
        };

        let access_source = if load_operation {
            GbaMachineArm7tdmiAccessSource::DataLoad
        } else {
            GbaMachineArm7tdmiAccessSource::DataStore
        };
        let access_region = first_data_access.access_region();
        let nonsequential_access_cycle_count = access_cycle_count_for_region(
            self.timing_surface,
            access_region,
            Arm7tdmiMemoryAccessWidth::Word,
            access_source,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        );
        let sequential_access_cycle_count = access_cycle_count_for_region(
            self.timing_surface,
            access_region,
            Arm7tdmiMemoryAccessWidth::Word,
            access_source,
            GbaMachineArm7tdmiAccessKind::Sequential,
        );
        let desired_body_cycle_count = block_data_transfer_body_cycle_count(
            nonsequential_access_cycle_count,
            sequential_access_cycle_count,
            u32::from(transfer_word_count),
            load_operation,
        );
        let overlap_added_cycle_count = if self.block_transfer_prefetch_overlap_buffering && access_region.allows_game_pak_prefetch_overlap() {
            self.record_game_pak_prefetch_overlap_from_wait_cycles(desired_body_cycle_count)?
        } else {
            0
        };
        let effective_desired_body_cycle_count = desired_body_cycle_count
            .checked_add(overlap_added_cycle_count)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI block-transfer body cycle count overflowed after applying Game Pak prefetch overlap"))?;
        self.block_transfer_prefetch_overlap_buffering = false;

        if effective_desired_body_cycle_count > self.data_access_cycle_count {
            self.accumulate_cycle_count(effective_desired_body_cycle_count - self.data_access_cycle_count)?;
        } else if effective_desired_body_cycle_count < self.data_access_cycle_count {
            self.total_cycle_count = self
                .total_cycle_count
                .checked_sub(self.data_access_cycle_count - effective_desired_body_cycle_count)
                .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count underflowed while correcting block-transfer timing"))?;
        }
        self.data_access_cycle_count = effective_desired_body_cycle_count;

        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn record_block_data_transfer_timing_correction(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        load_operation: bool,
        transfer_word_count: u8,
    ) -> Result<(), DolrusError> {
        self.refresh_timing_surface(GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank));
        self.record_block_data_transfer_timing_correction_with_current_timing_surface(load_operation, transfer_word_count)
    }

    pub(crate) const fn finish(self) -> GbaMachineArm7tdmiInstructionTimingOutcome {
        GbaMachineArm7tdmiInstructionTimingOutcome::new(self.total_cycle_count, self.game_pak_prefetch_state)
    }

    pub(crate) const fn total_cycle_count(&self) -> u32 {
        self.total_cycle_count
    }

    pub(crate) const fn current_instruction_address(&self) -> u32 {
        self.current_instruction_address
    }

    pub(crate) const fn current_execution_mode(&self) -> ArmExecutionMode {
        self.current_execution_mode
    }

    pub(crate) const fn instruction_fetch_pending(&self) -> bool {
        self.instruction_fetch_pending
    }

    fn record_data_access_with_current_timing_surface(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        access_source: GbaMachineArm7tdmiAccessSource,
    ) -> Result<(), DolrusError> {
        let data_access = self.record_data_access_base_with_current_timing_surface(address, access_width, access_source)?;
        self.record_data_access_prefetch_overlap_with_current_timing_surface(data_access)
    }

    fn record_data_access_prefetch_overlap_with_current_timing_surface(
        &mut self,
        data_access: GbaMachineArm7tdmiDataAccessTimingRecord,
    ) -> Result<(), DolrusError> {
        let overlap_added_cycle_count = if !self.block_transfer_prefetch_overlap_buffering {
            self.record_game_pak_prefetch_overlap_from_data_access(data_access)?
        } else {
            0
        };

        if overlap_added_cycle_count != 0 {
            self.data_access_cycle_count = self
                .data_access_cycle_count
                .checked_add(overlap_added_cycle_count)
                .ok_or_else(|| DolrusError::new("GBA ARM7TDMI data-access cycle count overflowed"))?;
        }

        Ok(())
    }

    fn record_data_access_base_with_current_timing_surface(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        access_source: GbaMachineArm7tdmiAccessSource,
    ) -> Result<GbaMachineArm7tdmiDataAccessTimingRecord, DolrusError> {
        let recorded_access = GbaMachineArm7tdmiRecordedAccess::new(address, access_width);
        let access_kind = match self.previous_data_access {
            Some(previous_data_access) if previous_data_access.is_sequential_continuation_of(recorded_access) => GbaMachineArm7tdmiAccessKind::Sequential,
            _ => GbaMachineArm7tdmiAccessKind::NonSequential,
        };
        let access_cycle_count = access_cycle_count_for_region(self.timing_surface, recorded_access.access_region(), access_width, access_source, access_kind);
        self.accumulate_cycle_count(access_cycle_count)?;
        self.data_access_cycle_count = self
            .data_access_cycle_count
            .checked_add(access_cycle_count)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI data-access cycle count overflowed"))?;
        if self.first_data_access.is_none() {
            self.first_data_access = Some(recorded_access);
        }
        self.previous_data_access = Some(recorded_access);

        Ok(GbaMachineArm7tdmiDataAccessTimingRecord {
            access_cycle_count,
            access_region: recorded_access.access_region(),
        })
    }

    fn accumulate_cycle_count(
        &mut self,
        cycle_count: u32,
    ) -> Result<(), DolrusError> {
        self.total_cycle_count = self
            .total_cycle_count
            .checked_add(cycle_count)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count overflowed"))?;
        Ok(())
    }

    fn consume_game_pak_prefetched_fetch_cycle_credit_for_current_instruction(&mut self) -> u32 {
        if self.fetch_kind != GbaMachineArm7tdmiFetchKind::Sequential || !self.timing_surface.game_pak_prefetch_enabled() {
            self.game_pak_prefetch_state = None;
            return 0;
        }

        if self
            .current_instruction_region
            .game_pak_waitstate_slot()
            .is_none()
        {
            self.game_pak_prefetch_state = None;
            return 0;
        }

        let Some(game_pak_prefetch_state) = self.game_pak_prefetch_state else {
            return 0;
        };
        if !game_pak_prefetch_state.matches(self.current_instruction_address) {
            self.game_pak_prefetch_state = None;
            return 0;
        }

        let consumed_halfword_count = game_pak_prefetch_state
            .prefetched_halfword_count()
            .min(instruction_fetch_halfword_count(self.current_execution_mode));
        let prefetch_cycle_credit = self.prefetched_fetch_cycle_credit(self.current_instruction_access_width, consumed_halfword_count);
        self.game_pak_prefetch_state = game_pak_prefetch_state.consume_prefetched_halfwords(self.current_execution_mode, consumed_halfword_count);

        prefetch_cycle_credit
    }

    #[cfg(test)]
    fn consume_game_pak_prefetched_fetch_cycle_credit(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> u32 {
        if address == self.current_instruction_address && access_width == self.current_instruction_access_width {
            return self.consume_game_pak_prefetched_fetch_cycle_credit_for_current_instruction();
        }

        self.game_pak_prefetch_state = None;
        0
    }

    fn record_game_pak_prefetch_overlap_from_data_access(
        &mut self,
        data_access: GbaMachineArm7tdmiDataAccessTimingRecord,
    ) -> Result<u32, DolrusError> {
        if !data_access.access_region.allows_game_pak_prefetch_overlap() {
            return Ok(0);
        }

        self.record_game_pak_prefetch_overlap_from_wait_cycles(data_access.access_cycle_count)
    }

    fn record_game_pak_prefetch_overlap_from_wait_cycles(
        &mut self,
        overlap_cycle_count: u32,
    ) -> Result<u32, DolrusError> {
        if overlap_cycle_count == 0 {
            return Ok(0);
        }

        let waitstate_control = self.timing_surface.waitstate_control();
        if !waitstate_control.game_pak_prefetch_enabled() {
            self.current_instruction_fetch_can_convert_nonsequential_to_sequential = false;
            self.game_pak_prefetch_state = None;
            return Ok(0);
        }

        if self.instruction_fetch_pending
            || self
                .current_instruction_region
                .game_pak_waitstate_slot()
                .is_none()
        {
            self.current_instruction_fetch_can_convert_nonsequential_to_sequential = false;
            self.game_pak_prefetch_state = None;
            return Ok(0);
        }

        self.convert_current_nonsequential_instruction_fetch_to_sequential()?;

        let next_instruction_address = self
            .current_instruction_address
            .wrapping_add(self.current_execution_mode.instruction_width_bytes());
        let current_prefetched_halfword_count = match self.game_pak_prefetch_state {
            Some(game_pak_prefetch_state) if game_pak_prefetch_state.matches(next_instruction_address) => game_pak_prefetch_state.prefetched_halfword_count(),
            _ => 0,
        };
        let remaining_prefetch_capacity_halfword_count = game_pak_prefetch_capacity_halfword_count().saturating_sub(current_prefetched_halfword_count);
        if remaining_prefetch_capacity_halfword_count == 0 {
            return Ok(0);
        }

        let first_additional_prefetched_halfword_address =
            next_instruction_address.wrapping_add(u32::from(current_prefetched_halfword_count) * Arm7tdmiMemoryAccessWidth::Halfword.byte_count());
        let overlap_progress = prefetch_overlap_progress(
            self.timing_surface,
            GbaMachineArm7tdmiAccessRegion::from_address(first_additional_prefetched_halfword_address),
            first_additional_prefetched_halfword_address,
            overlap_cycle_count,
            remaining_prefetch_capacity_halfword_count,
        )?;
        let additional_overlap_cycle_count = overlap_progress
            .required_overlap_cycle_count
            .saturating_sub(overlap_cycle_count);
        if additional_overlap_cycle_count != 0 {
            self.accumulate_cycle_count(additional_overlap_cycle_count)?;
        }
        let prefetched_halfword_count = current_prefetched_halfword_count
            .saturating_add(overlap_progress.additional_prefetched_halfword_count)
            .min(game_pak_prefetch_capacity_halfword_count());

        self.game_pak_prefetch_state = Some(GbaMachineArm7tdmiGamePakPrefetchState::new(next_instruction_address, prefetched_halfword_count));

        Ok(additional_overlap_cycle_count)
    }

    fn convert_current_nonsequential_instruction_fetch_to_sequential(&mut self) -> Result<(), DolrusError> {
        if !self.current_instruction_fetch_can_convert_nonsequential_to_sequential {
            return Ok(());
        }

        let current_fetch_conversion_credit = self
            .current_instruction_nonsequential_fetch_cycle_count
            .saturating_sub(self.current_instruction_sequential_fetch_cycle_count);
        if current_fetch_conversion_credit != 0 {
            self.total_cycle_count = self
                .total_cycle_count
                .checked_sub(current_fetch_conversion_credit)
                .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count underflowed while applying Game Pak prefetch overlap"))?;
        }

        self.current_instruction_fetch_can_convert_nonsequential_to_sequential = false;
        Ok(())
    }

    const fn current_instruction_fetch_cycle_count(
        &self,
        access_kind: GbaMachineArm7tdmiAccessKind,
    ) -> u32 {
        match access_kind {
            GbaMachineArm7tdmiAccessKind::NonSequential => self.current_instruction_nonsequential_fetch_cycle_count,
            GbaMachineArm7tdmiAccessKind::Sequential => self.current_instruction_sequential_fetch_cycle_count,
        }
    }

    fn prefetched_fetch_cycle_credit(
        &self,
        access_width: Arm7tdmiMemoryAccessWidth,
        consumed_halfword_count: u8,
    ) -> u32 {
        if consumed_halfword_count == 0 {
            return 0;
        }

        let full_waitstate_cycle_count = instruction_fetch_waitstate_cycle_count_for_region(
            self.timing_surface,
            self.current_instruction_region,
            access_width,
            GbaMachineArm7tdmiAccessKind::Sequential,
        );
        if consumed_halfword_count >= instruction_fetch_halfword_count(self.current_execution_mode) {
            return full_waitstate_cycle_count;
        }

        let sequential_halfword_waitstate_cycle_count = instruction_fetch_waitstate_cycle_count_for_region(
            self.timing_surface,
            self.current_instruction_region,
            Arm7tdmiMemoryAccessWidth::Halfword,
            GbaMachineArm7tdmiAccessKind::Sequential,
        );

        full_waitstate_cycle_count.saturating_sub(sequential_halfword_waitstate_cycle_count)
    }
}

struct GbaMachineArm7tdmiPrefetchOverlapProgress {
    additional_prefetched_halfword_count: u8,
    required_overlap_cycle_count: u32,
}

fn prefetch_overlap_progress(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    first_prefetched_halfword_region: GbaMachineArm7tdmiAccessRegion,
    first_prefetched_halfword_address: u32,
    overlap_cycle_count: u32,
    remaining_prefetch_capacity_halfword_count: u8,
) -> Result<GbaMachineArm7tdmiPrefetchOverlapProgress, DolrusError> {
    if overlap_cycle_count == 0 || remaining_prefetch_capacity_halfword_count == 0 {
        return Ok(GbaMachineArm7tdmiPrefetchOverlapProgress {
            additional_prefetched_halfword_count: 0,
            required_overlap_cycle_count: 0,
        });
    }

    let mut additional_prefetched_halfword_count = 0;
    let mut next_prefetched_halfword_address = first_prefetched_halfword_address;
    let mut next_prefetched_halfword_region = first_prefetched_halfword_region;
    let mut required_overlap_cycle_count: u32 = 0;
    while additional_prefetched_halfword_count < remaining_prefetch_capacity_halfword_count {
        let prefetched_halfword_cycle_count =
            prefetched_halfword_cycle_count_for_region(timing_surface, next_prefetched_halfword_region, additional_prefetched_halfword_count == 0)?;
        required_overlap_cycle_count = required_overlap_cycle_count
            .checked_add(prefetched_halfword_cycle_count)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI Game Pak prefetch overlap cycle count overflowed"))?;
        additional_prefetched_halfword_count += 1;
        if required_overlap_cycle_count >= overlap_cycle_count {
            break;
        }
        next_prefetched_halfword_address = next_prefetched_halfword_address.wrapping_add(Arm7tdmiMemoryAccessWidth::Halfword.byte_count());
        next_prefetched_halfword_region = GbaMachineArm7tdmiAccessRegion::from_address(next_prefetched_halfword_address);
    }

    Ok(GbaMachineArm7tdmiPrefetchOverlapProgress {
        additional_prefetched_halfword_count,
        required_overlap_cycle_count,
    })
}

#[cfg(test)]
fn prefetch_overlap_progress_for_register_bank(
    register_bank: &GbaIoRegisterBank,
    first_prefetched_halfword_address: u32,
    overlap_cycle_count: u32,
    remaining_prefetch_capacity_halfword_count: u8,
) -> Result<GbaMachineArm7tdmiPrefetchOverlapProgress, DolrusError> {
    prefetch_overlap_progress(
        GbaMachineArm7tdmiTimingSurface::from_register_bank(register_bank),
        GbaMachineArm7tdmiAccessRegion::from_address(first_prefetched_halfword_address),
        first_prefetched_halfword_address,
        overlap_cycle_count,
        remaining_prefetch_capacity_halfword_count,
    )
}

fn prefetched_halfword_cycle_count_for_region(
    timing_surface: GbaMachineArm7tdmiTimingSurface,
    access_region: GbaMachineArm7tdmiAccessRegion,
    include_fetch_base_cycle: bool,
) -> Result<u32, DolrusError> {
    let waitstate_cycle_count = instruction_fetch_waitstate_cycle_count_for_region(
        timing_surface,
        access_region,
        Arm7tdmiMemoryAccessWidth::Halfword,
        GbaMachineArm7tdmiAccessKind::Sequential,
    );
    if !include_fetch_base_cycle {
        return Ok(waitstate_cycle_count);
    }

    base_access_cycle_count(GbaMachineArm7tdmiAccessSource::InstructionFetch)
        .checked_add(waitstate_cycle_count)
        .ok_or_else(|| DolrusError::new("GBA ARM7TDMI Game Pak prefetch halfword cycle count overflowed"))
}

#[inline]
fn block_data_transfer_body_cycle_count(
    nonsequential_access_cycle_count: u32,
    sequential_access_cycle_count: u32,
    transfer_word_count: u32,
    load_operation: bool,
) -> u32 {
    debug_assert!(transfer_word_count <= 16);
    debug_assert!(nonsequential_access_cycle_count <= u32::from(u8::MAX));
    debug_assert!(sequential_access_cycle_count <= u32::from(u8::MAX));
    debug_assert!(
        transfer_word_count
            .saturating_add(1)
            .saturating_mul(sequential_access_cycle_count)
            >= nonsequential_access_cycle_count
    );

    let repeated_sequential_body_cycle_count = (transfer_word_count + 1) * sequential_access_cycle_count - nonsequential_access_cycle_count;

    if !load_operation {
        return repeated_sequential_body_cycle_count;
    }

    debug_assert!(repeated_sequential_body_cycle_count >= transfer_word_count);
    repeated_sequential_body_cycle_count - transfer_word_count + 1
}

#[cfg(test)]
mod instruction_cycle_counter_tests;
