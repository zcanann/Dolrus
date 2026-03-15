use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::GbaIoRegisterBank;

use super::{
    access_cycles::{
        GBA_GAME_PAK_START_ADDRESS, GbaMachineArm7tdmiAccessKind, GbaMachineArm7tdmiAccessSource, access_cycle_count, base_access_cycle_count,
        game_pak_waitstate_slot_for_address, instruction_fetch_access_cycle_count, instruction_fetch_access_width, prefetch_capacity_instruction_fetch_count,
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
    current_execution_mode: ArmExecutionMode,
    current_instruction_address: u32,
    current_instruction_fetch_can_convert_nonsequential_to_sequential: bool,
    fetch_kind: GbaMachineArm7tdmiFetchKind,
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
            current_execution_mode: execution_mode,
            current_instruction_address: instruction_address,
            current_instruction_fetch_can_convert_nonsequential_to_sequential: false,
            fetch_kind,
            game_pak_prefetch_state,
            instruction_fetch_pending: true,
            previous_data_access: None,
            total_cycle_count: 0,
        }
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
        self.current_instruction_fetch_can_convert_nonsequential_to_sequential = false;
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

    pub(crate) const fn finish(self) -> GbaMachineArm7tdmiInstructionTimingOutcome {
        GbaMachineArm7tdmiInstructionTimingOutcome::new(self.total_cycle_count, self.game_pak_prefetch_state)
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

        let fetch_consumed_from_prefetch = self.instruction_fetch_pending && self.consume_game_pak_prefetched_fetch(register_bank, address, access_width);
        let access_cycle_count = if fetch_consumed_from_prefetch {
            base_access_cycle_count(access_source)
        } else {
            access_cycle_count(register_bank, address, access_width, access_source, access_kind)
        };
        self.accumulate_cycle_count(access_cycle_count)?;

        if self.instruction_fetch_pending {
            self.instruction_fetch_pending = false;
            self.current_instruction_fetch_can_convert_nonsequential_to_sequential = !fetch_consumed_from_prefetch
                && self.fetch_kind == GbaMachineArm7tdmiFetchKind::NonSequential
                && address == self.current_instruction_address
                && access_width == instruction_fetch_access_width(self.current_execution_mode)
                && game_pak_waitstate_slot_for_address(self.current_instruction_address).is_some();
            self.previous_data_access = None;
        } else {
            self.record_game_pak_prefetch_overlap_from_data_access(register_bank, address, access_cycle_count)?;
            self.previous_data_access = Some(GbaMachineArm7tdmiRecordedAccess::new(address, access_width)?);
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

    fn consume_game_pak_prefetched_fetch(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> bool {
        if self.fetch_kind != GbaMachineArm7tdmiFetchKind::Sequential
            || access_width != instruction_fetch_access_width(self.current_execution_mode)
            || address != self.current_instruction_address
            || !register_bank
                .waitstate_control_register()
                .game_pak_prefetch_enabled()
        {
            self.game_pak_prefetch_state = None;
            return false;
        }

        if game_pak_waitstate_slot_for_address(self.current_instruction_address).is_none() {
            self.game_pak_prefetch_state = None;
            return false;
        }

        let Some(game_pak_prefetch_state) = self.game_pak_prefetch_state else {
            return false;
        };
        if !game_pak_prefetch_state.matches(self.current_instruction_address, self.current_execution_mode) {
            self.game_pak_prefetch_state = None;
            return false;
        }

        self.game_pak_prefetch_state = game_pak_prefetch_state.consume_prefetched_instruction_fetch();
        true
    }

    fn record_game_pak_prefetch_overlap_from_data_access(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        accessed_address: u32,
        access_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        if accessed_address >= GBA_GAME_PAK_START_ADDRESS {
            return Ok(());
        }

        self.record_game_pak_prefetch_overlap_from_wait_cycles(register_bank, access_cycle_count)
    }

    fn record_game_pak_prefetch_overlap_from_wait_cycles(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        overlap_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        if overlap_cycle_count == 0 {
            return Ok(());
        }

        let waitstate_control = register_bank.waitstate_control_register();
        if !waitstate_control.game_pak_prefetch_enabled() {
            self.current_instruction_fetch_can_convert_nonsequential_to_sequential = false;
            self.game_pak_prefetch_state = None;
            return Ok(());
        }

        if self.instruction_fetch_pending || game_pak_waitstate_slot_for_address(self.current_instruction_address).is_none() {
            self.current_instruction_fetch_can_convert_nonsequential_to_sequential = false;
            self.game_pak_prefetch_state = None;
            return Ok(());
        }

        self.convert_current_nonsequential_instruction_fetch_to_sequential(register_bank)?;

        let next_instruction_address = self
            .current_instruction_address
            .wrapping_add(self.current_execution_mode.instruction_width_bytes());
        let sequential_fetch_cycle_count = instruction_fetch_access_cycle_count(
            register_bank,
            next_instruction_address,
            instruction_fetch_access_width(self.current_execution_mode),
            GbaMachineArm7tdmiAccessKind::Sequential,
        );
        if sequential_fetch_cycle_count == 0 {
            return Ok(());
        }

        let additional_prefetched_fetch_count =
            (overlap_cycle_count / sequential_fetch_cycle_count).min(u32::from(prefetch_capacity_instruction_fetch_count(self.current_execution_mode)));
        if additional_prefetched_fetch_count == 0 {
            return Ok(());
        }

        let current_prefetched_fetch_count = match self.game_pak_prefetch_state {
            Some(game_pak_prefetch_state)
                if game_pak_prefetch_state.execution_mode() == self.current_execution_mode
                    && game_pak_prefetch_state.next_instruction_address() == next_instruction_address =>
            {
                game_pak_prefetch_state.prefetched_instruction_fetch_count()
            }
            _ => 0,
        };
        let prefetched_instruction_fetch_count = u32::from(current_prefetched_fetch_count)
            .saturating_add(additional_prefetched_fetch_count)
            .min(u32::from(prefetch_capacity_instruction_fetch_count(self.current_execution_mode))) as u8;

        self.game_pak_prefetch_state = Some(GbaMachineArm7tdmiGamePakPrefetchState::new(
            next_instruction_address,
            self.current_execution_mode,
            prefetched_instruction_fetch_count,
        ));

        Ok(())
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
}

#[cfg(test)]
mod tests {
    use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
    use emulation_arm_core::ArmExecutionMode;
    use emulation_gba_io::{GBA_IO_REGISTER_WAITCNT_OFFSET, GbaIoRegisterBank};

    use super::{GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionCycleCounter};
    use crate::gba_machine::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;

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
            Some(GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, ArmExecutionMode::Thumb, 3,)),
        );
    }

    #[test]
    fn converts_the_current_arm_rom_fetch_to_sequential_when_internal_wait_cycles_overlap() {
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

        assert_eq!(timing_outcome.total_cycle_count(), 5);
        assert_eq!(timing_outcome.game_pak_prefetch_state(), None);
    }
}
