use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::GbaIoRegisterBank;

use super::{
    access_cycles::{
        GBA_GAME_PAK_START_ADDRESS, GbaMachineArm7tdmiAccessKind, GbaMachineArm7tdmiAccessSource, access_cycle_count, base_access_cycle_count,
        game_pak_prefetch_capacity_halfword_count, game_pak_waitstate_slot_for_address, instruction_fetch_access_cycle_count, instruction_fetch_access_width,
        instruction_fetch_halfword_count, instruction_fetch_waitstate_cycle_count,
    },
    game_pak_prefetch::GbaMachineArm7tdmiGamePakPrefetchState,
    recorded_access::GbaMachineArm7tdmiRecordedAccess,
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiInstructionCycleCounter {
    block_transfer_prefetch_overlap_buffering: bool,
    current_execution_mode: ArmExecutionMode,
    current_instruction_address: u32,
    current_instruction_fetch_can_convert_nonsequential_to_sequential: bool,
    data_access_cycle_count: u32,
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    first_data_access: Option<GbaMachineArm7tdmiRecordedAccess>,
    game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    instruction_fetch_pending: bool,
    previous_data_access: Option<GbaMachineArm7tdmiRecordedAccess>,
    total_cycle_count: u32,
}

impl GbaMachineArm7tdmiInstructionCycleCounter {
    pub(crate) const fn new(
        fetch_kind: GbaMachineArm7tdmiFetchKind,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    ) -> Self {
        Self {
            block_transfer_prefetch_overlap_buffering: false,
            current_execution_mode: execution_mode,
            current_instruction_address: instruction_address,
            current_instruction_fetch_can_convert_nonsequential_to_sequential: false,
            data_access_cycle_count: 0,
            fetch_kind,
            first_data_access: None,
            game_pak_prefetch_state,
            instruction_fetch_pending: true,
            previous_data_access: None,
            total_cycle_count: 0,
        }
    }

    pub(crate) fn buffer_block_transfer_prefetch_overlap(&mut self) {
        self.block_transfer_prefetch_overlap_buffering = true;
    }

    pub(crate) fn record_load(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        self.record_access(register_bank, address, access_width, GbaMachineArm7tdmiAccessSource::DataLoad)
    }

    pub(crate) fn record_store(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<(), DolrusError> {
        self.record_access(register_bank, address, access_width, GbaMachineArm7tdmiAccessSource::DataStore)
    }

    pub(crate) fn record_control_transfer_pipeline_refill(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        target_instruction_address: u32,
        target_execution_mode: ArmExecutionMode,
    ) -> Result<(), DolrusError> {
        let access_width = instruction_fetch_access_width(target_execution_mode);
        let refill_cycle_count = instruction_fetch_access_cycle_count(
            register_bank,
            target_instruction_address,
            access_width,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        )
        .checked_add(instruction_fetch_access_cycle_count(
            register_bank,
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

    pub(crate) fn record_prefetchable_wait_cycles(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        cycle_count: u32,
    ) -> Result<(), DolrusError> {
        self.accumulate_cycle_count(cycle_count)?;
        self.record_game_pak_prefetch_overlap_from_wait_cycles(register_bank, cycle_count)?;
        Ok(())
    }

    pub(crate) fn record_data_access_fetch_penalty(
        &mut self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<(), DolrusError> {
        let Some(previous_data_access) = self.previous_data_access else {
            return Ok(());
        };

        let representative_address = previous_data_access.region_representative_address();
        let fetch_access_width = instruction_fetch_access_width(self.current_execution_mode);
        let fetch_penalty_cycle_count = instruction_fetch_waitstate_cycle_count(
            register_bank,
            representative_address,
            fetch_access_width,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        )
        .saturating_sub(instruction_fetch_waitstate_cycle_count(
            register_bank,
            representative_address,
            fetch_access_width,
            GbaMachineArm7tdmiAccessKind::Sequential,
        ));

        self.accumulate_cycle_count(fetch_penalty_cycle_count)
    }

    pub(crate) fn record_block_data_transfer_timing_correction(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        load_operation: bool,
        transfer_word_count: u8,
    ) -> Result<(), DolrusError> {
        let Some(first_data_access) = self.first_data_access else {
            return Ok(());
        };

        let representative_address = first_data_access.region_representative_address();
        let access_source = if load_operation {
            GbaMachineArm7tdmiAccessSource::DataLoad
        } else {
            GbaMachineArm7tdmiAccessSource::DataStore
        };
        let nonsequential_access_cycle_count = access_cycle_count(
            register_bank,
            representative_address,
            Arm7tdmiMemoryAccessWidth::Word,
            access_source,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        );
        let sequential_access_cycle_count = access_cycle_count(
            register_bank,
            representative_address,
            Arm7tdmiMemoryAccessWidth::Word,
            access_source,
            GbaMachineArm7tdmiAccessKind::Sequential,
        );
        let desired_body_cycle_count = desired_block_data_transfer_body_cycle_count(
            nonsequential_access_cycle_count,
            sequential_access_cycle_count,
            u32::from(transfer_word_count),
            load_operation,
        )?;
        let overlap_added_cycle_count = if self.block_transfer_prefetch_overlap_buffering && representative_address < GBA_GAME_PAK_START_ADDRESS {
            self.record_game_pak_prefetch_overlap_from_wait_cycles(register_bank, desired_body_cycle_count)?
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

    pub(crate) const fn finish(self) -> GbaMachineArm7tdmiInstructionTimingOutcome {
        GbaMachineArm7tdmiInstructionTimingOutcome::new(self.total_cycle_count, self.game_pak_prefetch_state)
    }

    pub(crate) const fn total_cycle_count(&self) -> u32 {
        self.total_cycle_count
    }

    fn record_access(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        default_source: GbaMachineArm7tdmiAccessSource,
    ) -> Result<(), DolrusError> {
        let (access_kind, access_source) = if self.instruction_fetch_pending {
            (
                match self.fetch_kind {
                    GbaMachineArm7tdmiFetchKind::NonSequential => GbaMachineArm7tdmiAccessKind::NonSequential,
                    GbaMachineArm7tdmiFetchKind::Sequential => GbaMachineArm7tdmiAccessKind::Sequential,
                },
                GbaMachineArm7tdmiAccessSource::InstructionFetch,
            )
        } else {
            let access_kind = match self.previous_data_access {
                Some(previous_data_access) if previous_data_access.is_sequential_continuation(address, access_width) => {
                    GbaMachineArm7tdmiAccessKind::Sequential
                }
                _ => GbaMachineArm7tdmiAccessKind::NonSequential,
            };
            (access_kind, default_source)
        };

        let prefetch_cycle_credit = if self.instruction_fetch_pending {
            self.consume_game_pak_prefetched_fetch_cycle_credit(register_bank, address, access_width)
        } else {
            0
        };
        let access_cycle_count = access_cycle_count(register_bank, address, access_width, access_source, access_kind)
            .checked_sub(prefetch_cycle_credit)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI prefetched fetch credit exceeded the fetch cycle count"))?;
        self.accumulate_cycle_count(access_cycle_count)?;

        if self.instruction_fetch_pending {
            self.instruction_fetch_pending = false;
            self.current_instruction_fetch_can_convert_nonsequential_to_sequential = prefetch_cycle_credit == 0
                && self.fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential
                && address == self.current_instruction_address
                && access_width == instruction_fetch_access_width(self.current_execution_mode)
                && game_pak_waitstate_slot_for_address(self.current_instruction_address).is_some();
            self.previous_data_access = None;
        } else {
            let overlap_added_cycle_count = if !self.block_transfer_prefetch_overlap_buffering {
                self.record_game_pak_prefetch_overlap_from_data_access(register_bank, address, access_cycle_count)?
            } else {
                0
            };
            let effective_data_access_cycle_count = access_cycle_count
                .checked_add(overlap_added_cycle_count)
                .ok_or_else(|| DolrusError::new("GBA ARM7TDMI data-access cycle count overflowed after applying Game Pak prefetch overlap"))?;
            self.data_access_cycle_count = self
                .data_access_cycle_count
                .checked_add(effective_data_access_cycle_count)
                .ok_or_else(|| DolrusError::new("GBA ARM7TDMI data-access cycle count overflowed"))?;
            let recorded_access = GbaMachineArm7tdmiRecordedAccess::new(address, access_width)?;
            if self.first_data_access.is_none() {
                self.first_data_access = Some(recorded_access);
            }
            self.previous_data_access = Some(recorded_access);
        }

        Ok(())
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

    fn consume_game_pak_prefetched_fetch_cycle_credit(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> u32 {
        if self.fetch_kind != GbaMachineArm7tdmiFetchKind::Sequential
            || access_width != instruction_fetch_access_width(self.current_execution_mode)
            || address != self.current_instruction_address
            || !register_bank
                .waitstate_control_register()
                .game_pak_prefetch_enabled()
        {
            self.game_pak_prefetch_state = None;
            return 0;
        }

        if game_pak_waitstate_slot_for_address(self.current_instruction_address).is_none() {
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
        let prefetch_cycle_credit = self.prefetched_fetch_cycle_credit(register_bank, address, access_width, consumed_halfword_count);
        self.game_pak_prefetch_state = game_pak_prefetch_state.consume_prefetched_halfwords(self.current_execution_mode, consumed_halfword_count);

        prefetch_cycle_credit
    }

    fn record_game_pak_prefetch_overlap_from_data_access(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        accessed_address: u32,
        access_cycle_count: u32,
    ) -> Result<u32, DolrusError> {
        if accessed_address >= GBA_GAME_PAK_START_ADDRESS {
            return Ok(0);
        }

        self.record_game_pak_prefetch_overlap_from_wait_cycles(register_bank, access_cycle_count)
    }

    fn record_game_pak_prefetch_overlap_from_wait_cycles(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        overlap_cycle_count: u32,
    ) -> Result<u32, DolrusError> {
        if overlap_cycle_count == 0 {
            return Ok(0);
        }

        let waitstate_control = register_bank.waitstate_control_register();
        if !waitstate_control.game_pak_prefetch_enabled() {
            self.current_instruction_fetch_can_convert_nonsequential_to_sequential = false;
            self.game_pak_prefetch_state = None;
            return Ok(0);
        }

        if self.instruction_fetch_pending || game_pak_waitstate_slot_for_address(self.current_instruction_address).is_none() {
            self.current_instruction_fetch_can_convert_nonsequential_to_sequential = false;
            self.game_pak_prefetch_state = None;
            return Ok(0);
        }

        self.convert_current_nonsequential_instruction_fetch_to_sequential(register_bank)?;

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
            register_bank,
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

    fn convert_current_nonsequential_instruction_fetch_to_sequential(
        &mut self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<(), DolrusError> {
        if !self.current_instruction_fetch_can_convert_nonsequential_to_sequential {
            return Ok(());
        }

        let instruction_fetch_access_width = instruction_fetch_access_width(self.current_execution_mode);
        let nonsequential_fetch_cycle_count = instruction_fetch_access_cycle_count(
            register_bank,
            self.current_instruction_address,
            instruction_fetch_access_width,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        );
        let sequential_fetch_cycle_count = instruction_fetch_access_cycle_count(
            register_bank,
            self.current_instruction_address,
            instruction_fetch_access_width,
            GbaMachineArm7tdmiAccessKind::Sequential,
        );
        let current_fetch_conversion_credit = nonsequential_fetch_cycle_count.saturating_sub(sequential_fetch_cycle_count);
        if current_fetch_conversion_credit != 0 {
            self.total_cycle_count = self
                .total_cycle_count
                .checked_sub(current_fetch_conversion_credit)
                .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count underflowed while applying Game Pak prefetch overlap"))?;
        }

        self.current_instruction_fetch_can_convert_nonsequential_to_sequential = false;
        Ok(())
    }

    fn prefetched_fetch_cycle_credit(
        &self,
        register_bank: &GbaIoRegisterBank,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        consumed_halfword_count: u8,
    ) -> u32 {
        if consumed_halfword_count == 0 {
            return 0;
        }

        let full_waitstate_cycle_count =
            instruction_fetch_waitstate_cycle_count(register_bank, address, access_width, GbaMachineArm7tdmiAccessKind::Sequential);
        if consumed_halfword_count >= instruction_fetch_halfword_count(self.current_execution_mode) {
            return full_waitstate_cycle_count;
        }

        let sequential_halfword_waitstate_cycle_count = instruction_fetch_waitstate_cycle_count(
            register_bank,
            address,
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
    register_bank: &GbaIoRegisterBank,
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
    let mut required_overlap_cycle_count: u32 = 0;
    while additional_prefetched_halfword_count < remaining_prefetch_capacity_halfword_count {
        let prefetched_halfword_cycle_count = if additional_prefetched_halfword_count == 0 {
            base_access_cycle_count(GbaMachineArm7tdmiAccessSource::InstructionFetch)
                .checked_add(instruction_fetch_waitstate_cycle_count(
                    register_bank,
                    next_prefetched_halfword_address,
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    GbaMachineArm7tdmiAccessKind::Sequential,
                ))
                .ok_or_else(|| DolrusError::new("GBA ARM7TDMI Game Pak prefetch halfword cycle count overflowed"))?
        } else {
            instruction_fetch_waitstate_cycle_count(
                register_bank,
                next_prefetched_halfword_address,
                Arm7tdmiMemoryAccessWidth::Halfword,
                GbaMachineArm7tdmiAccessKind::Sequential,
            )
        };
        required_overlap_cycle_count = required_overlap_cycle_count
            .checked_add(prefetched_halfword_cycle_count)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI Game Pak prefetch overlap cycle count overflowed"))?;
        additional_prefetched_halfword_count += 1;
        if required_overlap_cycle_count >= overlap_cycle_count {
            break;
        }
        next_prefetched_halfword_address = next_prefetched_halfword_address.wrapping_add(Arm7tdmiMemoryAccessWidth::Halfword.byte_count());
    }

    Ok(GbaMachineArm7tdmiPrefetchOverlapProgress {
        additional_prefetched_halfword_count,
        required_overlap_cycle_count,
    })
}

fn desired_block_data_transfer_body_cycle_count(
    nonsequential_access_cycle_count: u32,
    sequential_access_cycle_count: u32,
    transfer_word_count: u32,
    load_operation: bool,
) -> Result<u32, DolrusError> {
    let repeated_sequential_body_cycle_count = transfer_word_count
        .checked_add(1)
        .and_then(|word_count| word_count.checked_mul(sequential_access_cycle_count))
        .and_then(|cycle_count| cycle_count.checked_sub(nonsequential_access_cycle_count))
        .ok_or_else(|| DolrusError::new("GBA ARM7TDMI block-transfer body cycle count overflowed"))?;

    if !load_operation {
        return Ok(repeated_sequential_body_cycle_count);
    }

    repeated_sequential_body_cycle_count
        .checked_sub(transfer_word_count)
        .and_then(|cycle_count| cycle_count.checked_add(1))
        .ok_or_else(|| DolrusError::new("GBA ARM7TDMI block-transfer load cycle count overflowed"))
}

#[cfg(test)]
mod tests {
    use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
    use emulation_arm_core::ArmExecutionMode;
    use emulation_gba_io::{GBA_IO_REGISTER_WAITCNT_OFFSET, GbaIoRegisterBank};

    use super::{
        GbaMachineArm7tdmiAccessKind, GbaMachineArm7tdmiAccessSource, GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionCycleCounter,
        access_cycle_count, desired_block_data_transfer_body_cycle_count, instruction_fetch_waitstate_cycle_count,
    };
    use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;

    const EWRAM_INSTRUCTION_ADDRESS: u32 = 0x0200_0000;
    const GAME_PAK_REGION_1_DATA_ADDRESS: u32 = 0x0A00_0100;
    const GAME_PAK_REGION_2_DATA_ADDRESS: u32 = 0x0C00_0100;
    const LOAD_MULTIPLE_TRANSFER_WORD_COUNT: u32 = 2;
    const TEST_WAITCNT: u16 = 0x0414;

    fn assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(
        execution_mode: ArmExecutionMode,
        data_address: u32,
        load_operation: bool,
    ) {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), TEST_WAITCNT)
            .unwrap();

        let instruction_access_width = match execution_mode {
            ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
            ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
        };
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, EWRAM_INSTRUCTION_ADDRESS, execution_mode, None);

        cycle_counter
            .record_load(&register_bank, EWRAM_INSTRUCTION_ADDRESS, instruction_access_width)
            .unwrap();
        if load_operation {
            cycle_counter
                .record_load(&register_bank, data_address, Arm7tdmiMemoryAccessWidth::Word)
                .unwrap();
            cycle_counter
                .record_load(&register_bank, data_address + 4, Arm7tdmiMemoryAccessWidth::Word)
                .unwrap();
        } else {
            cycle_counter
                .record_store(&register_bank, data_address, Arm7tdmiMemoryAccessWidth::Word)
                .unwrap();
            cycle_counter
                .record_store(&register_bank, data_address + 4, Arm7tdmiMemoryAccessWidth::Word)
                .unwrap();
        }
        cycle_counter
            .record_block_data_transfer_timing_correction(&register_bank, load_operation, LOAD_MULTIPLE_TRANSFER_WORD_COUNT as u8)
            .unwrap();
        cycle_counter
            .record_data_access_fetch_penalty(&register_bank)
            .unwrap();

        assert_eq!(
            cycle_counter.finish().total_cycle_count(),
            expected_game_pak_block_transfer_cycle_count(&register_bank, execution_mode, data_address, load_operation)
        );
    }

    fn expected_game_pak_block_transfer_cycle_count(
        register_bank: &GbaIoRegisterBank,
        execution_mode: ArmExecutionMode,
        data_address: u32,
        load_operation: bool,
    ) -> u32 {
        let instruction_access_width = match execution_mode {
            ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
            ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
        };
        let instruction_fetch_cycle_count = access_cycle_count(
            register_bank,
            EWRAM_INSTRUCTION_ADDRESS,
            instruction_access_width,
            GbaMachineArm7tdmiAccessSource::InstructionFetch,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        );
        let access_source = if load_operation {
            GbaMachineArm7tdmiAccessSource::DataLoad
        } else {
            GbaMachineArm7tdmiAccessSource::DataStore
        };
        let nonsequential_data_access_cycle_count = access_cycle_count(
            register_bank,
            data_address,
            Arm7tdmiMemoryAccessWidth::Word,
            access_source,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        );
        let sequential_data_access_cycle_count = access_cycle_count(
            register_bank,
            data_address,
            Arm7tdmiMemoryAccessWidth::Word,
            access_source,
            GbaMachineArm7tdmiAccessKind::Sequential,
        );
        let block_transfer_body_cycle_count = desired_block_data_transfer_body_cycle_count(
            nonsequential_data_access_cycle_count,
            sequential_data_access_cycle_count,
            LOAD_MULTIPLE_TRANSFER_WORD_COUNT,
            load_operation,
        )
        .unwrap();
        let post_data_fetch_penalty_cycle_count = instruction_fetch_waitstate_cycle_count(
            register_bank,
            data_address,
            instruction_access_width,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        )
        .saturating_sub(instruction_fetch_waitstate_cycle_count(
            register_bank,
            data_address,
            instruction_access_width,
            GbaMachineArm7tdmiAccessKind::Sequential,
        ));

        instruction_fetch_cycle_count + block_transfer_body_cycle_count + post_data_fetch_penalty_cycle_count
    }

    #[test]
    fn counts_default_ewram_instruction_fetch_cycles() {
        let register_bank = GbaIoRegisterBank::new();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_00C0, ArmExecutionMode::Arm, None);

        cycle_counter
            .record_load(&register_bank, 0x0200_00C0, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        assert_eq!(cycle_counter.finish().total_cycle_count(), 6);
    }

    #[test]
    fn counts_waitcnt_adjusted_game_pak_fetch_cycles() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Arm, None);

        cycle_counter
            .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        assert_eq!(cycle_counter.finish().total_cycle_count(), 6);
    }

    #[test]
    fn counts_control_transfer_pipeline_refill_cycles_for_arm_game_pak_targets() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::Sequential, 0x0800_0000, ArmExecutionMode::Arm, None);

        cycle_counter
            .record_control_transfer_pipeline_refill(&register_bank, 0x0800_0000, ArmExecutionMode::Arm)
            .unwrap();

        assert_eq!(cycle_counter.finish().total_cycle_count(), 10);
    }

    #[test]
    fn clears_remaining_arm_prefetch_queue_when_control_transfer_refills_the_thumb_pipeline() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
            GbaMachineArm7tdmiFetchKind::Sequential,
            0x0800_0004,
            ArmExecutionMode::Arm,
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 4)),
        );

        cycle_counter
            .record_load(&register_bank, 0x0800_0004, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_control_transfer_pipeline_refill(&register_bank, 0x0800_0020, ArmExecutionMode::Thumb)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 7);
        assert_eq!(timing_outcome.game_pak_prefetch_state(), None);
    }

    #[test]
    fn clears_remaining_thumb_prefetch_queue_when_control_transfer_refills_the_arm_pipeline() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
            GbaMachineArm7tdmiFetchKind::Sequential,
            0x0800_0002,
            ArmExecutionMode::Thumb,
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, 4)),
        );

        cycle_counter
            .record_load(&register_bank, 0x0800_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();
        cycle_counter
            .record_control_transfer_pipeline_refill(&register_bank, 0x0800_0020, ArmExecutionMode::Arm)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 11);
        assert_eq!(timing_outcome.game_pak_prefetch_state(), None);
    }

    #[test]
    fn converts_non_rom_load_stalls_into_future_thumb_prefetch_credit() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Thumb, None);

        cycle_counter
            .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 9);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, 6,)),
        );
    }

    #[test]
    fn extends_an_existing_thumb_prefetch_queue_without_exceeding_hardware_capacity() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
            GbaMachineArm7tdmiFetchKind::Sequential,
            0x0800_0002,
            ArmExecutionMode::Thumb,
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, 7)),
        );

        cycle_counter
            .record_load(&register_bank, 0x0800_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 8);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 8)),
        );
    }

    #[test]
    fn discards_stale_thumb_prefetch_state_before_banking_new_overlap_credit() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
            GbaMachineArm7tdmiFetchKind::Sequential,
            0x0800_0002,
            ArmExecutionMode::Thumb,
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0006, 4)),
        );

        cycle_counter
            .record_load(&register_bank, 0x0800_0002, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 9);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 6)),
        );
    }

    #[test]
    fn limits_thumb_prefetch_queue_expansion_when_overlap_crosses_into_a_slower_game_pak_waitstate_region() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x09FF_FFFC, ArmExecutionMode::Thumb, None);

        cycle_counter
            .record_load(&register_bank, 0x09FF_FFFC, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 12);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFE, 3)),
        );
    }

    #[test]
    fn limits_arm_prefetch_queue_expansion_when_overlap_crosses_into_a_slower_game_pak_waitstate_region() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x09FF_FFF8, ArmExecutionMode::Arm, None);

        cycle_counter
            .record_load(&register_bank, 0x09FF_FFF8, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 11);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFC, 3)),
        );
    }

    #[test]
    fn extends_existing_thumb_prefetch_credit_using_the_waitstate_of_the_next_boundary_crossing_halfword() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
            GbaMachineArm7tdmiFetchKind::Sequential,
            0x09FF_FFFC,
            ArmExecutionMode::Thumb,
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFC, 3)),
        );

        cycle_counter
            .record_load(&register_bank, 0x09FF_FFFC, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 10);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFE, 4)),
        );
    }

    #[test]
    fn extends_existing_arm_prefetch_credit_using_the_waitstate_of_the_next_boundary_crossing_halfword() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
            GbaMachineArm7tdmiFetchKind::Sequential,
            0x09FF_FFF8,
            ArmExecutionMode::Arm,
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFF8, 4)),
        );

        cycle_counter
            .record_load(&register_bank, 0x09FF_FFF8, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 10);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x09FF_FFFC, 4)),
        );
    }

    #[test]
    fn extends_existing_arm_prefetch_credit_across_a_faster_rom1_to_rom2_waitstate_boundary() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
            GbaMachineArm7tdmiFetchKind::Sequential,
            0x0BFF_FFF8,
            ArmExecutionMode::Arm,
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0BFF_FFF8, 4)),
        );

        cycle_counter
            .record_load(&register_bank, 0x0BFF_FFF8, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 8);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0BFF_FFFC, 8)),
        );
    }

    #[test]
    fn extends_existing_thumb_prefetch_credit_across_a_faster_rom1_to_rom2_waitstate_boundary() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(
            GbaMachineArm7tdmiFetchKind::Sequential,
            0x0BFF_FFFC,
            ArmExecutionMode::Thumb,
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0BFF_FFFC, 3)),
        );

        cycle_counter
            .record_load(&register_bank, 0x0BFF_FFFC, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0200_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 8);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0BFF_FFFE, 8)),
        );
    }

    #[test]
    fn extends_internal_wait_cycles_to_cover_the_first_arm_prefetched_halfword() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Arm, None);

        cycle_counter
            .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_prefetchable_wait_cycles(&register_bank, 1)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 6);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 1)),
        );
    }

    #[test]
    fn extends_internal_wait_cycles_to_cover_the_first_thumb_prefetched_halfword() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4414)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Thumb, None);

        cycle_counter
            .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();
        cycle_counter
            .record_prefetchable_wait_cycles(&register_bank, 1)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 4);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, 1)),
        );
    }

    #[test]
    fn extends_non_rom_store_cycles_to_cover_the_first_thumb_prefetched_halfword() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4404)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Thumb, None);

        cycle_counter
            .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();
        cycle_counter
            .record_store(&register_bank, 0x0400_0204, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 6);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, 1)),
        );
    }

    #[test]
    fn extends_non_rom_store_cycles_to_cover_the_first_arm_prefetched_halfword() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4404)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Arm, None);

        cycle_counter
            .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_store(&register_bank, 0x0400_0204, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 9);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 1)),
        );
    }

    #[test]
    fn corrects_arm_game_pak_store_multiple_cycles_to_the_mgba_block_transfer_body() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_0000, ArmExecutionMode::Arm, None);

        cycle_counter
            .record_load(&register_bank, 0x0200_0000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_store(&register_bank, 0x0800_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_store(&register_bank, 0x0800_0104, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_block_data_transfer_timing_correction(&register_bank, false, 2)
            .unwrap();
        cycle_counter
            .record_data_access_fetch_penalty(&register_bank)
            .unwrap();

        assert_eq!(cycle_counter.finish().total_cycle_count(), 14);
    }

    #[test]
    fn corrects_arm_game_pak_load_multiple_cycles_to_the_mgba_block_transfer_body() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_0000, ArmExecutionMode::Arm, None);

        cycle_counter
            .record_load(&register_bank, 0x0200_0000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0800_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0800_0104, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_block_data_transfer_timing_correction(&register_bank, true, 2)
            .unwrap();
        cycle_counter
            .record_data_access_fetch_penalty(&register_bank)
            .unwrap();

        assert_eq!(cycle_counter.finish().total_cycle_count(), 15);
    }

    #[test]
    fn corrects_arm_game_pak_load_multiple_cycles_to_the_waitstate1_block_transfer_body() {
        assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_1_DATA_ADDRESS, true);
    }

    #[test]
    fn corrects_arm_game_pak_load_multiple_cycles_to_the_waitstate2_block_transfer_body() {
        assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_2_DATA_ADDRESS, true);
    }

    #[test]
    fn corrects_arm_game_pak_store_multiple_cycles_to_the_waitstate1_block_transfer_body() {
        assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_1_DATA_ADDRESS, false);
    }

    #[test]
    fn corrects_arm_game_pak_store_multiple_cycles_to_the_waitstate2_block_transfer_body() {
        assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Arm, GAME_PAK_REGION_2_DATA_ADDRESS, false);
    }

    #[test]
    fn corrects_thumb_game_pak_store_multiple_cycles_to_keep_the_thumb_post_penalty() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_0000, ArmExecutionMode::Thumb, None);

        cycle_counter
            .record_load(&register_bank, 0x0200_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();
        cycle_counter
            .record_store(&register_bank, 0x0800_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_store(&register_bank, 0x0800_0104, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_block_data_transfer_timing_correction(&register_bank, false, 2)
            .unwrap();
        cycle_counter
            .record_data_access_fetch_penalty(&register_bank)
            .unwrap();

        assert_eq!(cycle_counter.finish().total_cycle_count(), 11);
    }

    #[test]
    fn corrects_thumb_game_pak_load_multiple_cycles_to_the_waitstate1_block_transfer_body() {
        assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_1_DATA_ADDRESS, true);
    }

    #[test]
    fn corrects_thumb_game_pak_load_multiple_cycles_to_the_waitstate2_block_transfer_body() {
        assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_2_DATA_ADDRESS, true);
    }

    #[test]
    fn corrects_thumb_game_pak_store_multiple_cycles_to_the_waitstate1_block_transfer_body() {
        assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_1_DATA_ADDRESS, false);
    }

    #[test]
    fn corrects_thumb_game_pak_store_multiple_cycles_to_the_waitstate2_block_transfer_body() {
        assert_game_pak_block_transfer_cycle_count_matches_waitstate_region(ArmExecutionMode::Thumb, GAME_PAK_REGION_2_DATA_ADDRESS, false);
    }

    #[test]
    fn corrects_empty_thumb_game_pak_load_multiple_lists_to_the_effective_sixteen_word_body() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0200_0000, ArmExecutionMode::Thumb, None);

        cycle_counter
            .record_load(&register_bank, 0x0200_0000, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0800_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_block_data_transfer_timing_correction(&register_bank, true, 16)
            .unwrap();
        cycle_counter
            .record_data_access_fetch_penalty(&register_bank)
            .unwrap();

        assert_eq!(cycle_counter.finish().total_cycle_count(), 68);
    }

    #[test]
    fn buffers_arm_iwram_load_multiple_prefetch_overlap_until_the_corrected_block_body_is_known() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x4404)
            .unwrap();
        let mut cycle_counter =
            GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential, 0x0800_0000, ArmExecutionMode::Arm, None);

        cycle_counter.buffer_block_transfer_prefetch_overlap();
        cycle_counter
            .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0300_0100, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_load(&register_bank, 0x0300_0104, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();
        cycle_counter
            .record_block_data_transfer_timing_correction(&register_bank, true, 2)
            .unwrap();

        let timing_outcome = cycle_counter.finish();

        assert_eq!(timing_outcome.total_cycle_count(), 9);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0004, 1)),
        );
    }
}
