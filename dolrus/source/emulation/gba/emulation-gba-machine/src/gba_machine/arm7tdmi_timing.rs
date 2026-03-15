use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::{GbaGamePakWaitstateSlot, GbaIoRegisterBank};

const GBA_GAME_PAK_START_ADDRESS: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiFetchKind {
    NonSequential,
    Sequential,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiAccessKind {
    NonSequential,
    Sequential,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiAccessSource {
    InstructionFetch,
    DataLoad,
    DataStore,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiRecordedAccess {
    access_width: Arm7tdmiMemoryAccessWidth,
    next_sequential_address: u32,
    region_index: u8,
}

impl GbaMachineArm7tdmiRecordedAccess {
    fn new(
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<Self, DolrusError> {
        let aligned_address = access_width.aligned_address(address);
        let next_sequential_address = aligned_address
            .checked_add(access_width.byte_count())
            .ok_or_else(|| DolrusError::new(format!("GBA ARM7TDMI timing address 0x{aligned_address:08X} overflowed")))?;
        Ok(Self {
            access_width,
            next_sequential_address,
            region_index: region_index_for_address(aligned_address),
        })
    }

    fn is_sequential_continuation(
        self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> bool {
        let aligned_address = access_width.aligned_address(address);
        self.region_index == region_index_for_address(aligned_address) && self.access_width == access_width && self.next_sequential_address == aligned_address
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiGamePakPrefetchState {
    execution_mode: ArmExecutionMode,
    next_instruction_address: u32,
    prefetched_instruction_fetch_count: u8,
}

impl GbaMachineArm7tdmiGamePakPrefetchState {
    const fn new(
        next_instruction_address: u32,
        execution_mode: ArmExecutionMode,
        prefetched_instruction_fetch_count: u8,
    ) -> Self {
        Self {
            execution_mode,
            next_instruction_address,
            prefetched_instruction_fetch_count,
        }
    }

    const fn consume_prefetched_instruction_fetch(self) -> Option<Self> {
        if self.prefetched_instruction_fetch_count <= 1 {
            return None;
        }

        Some(Self::new(
            self.next_instruction_address
                .wrapping_add(self.execution_mode.instruction_width_bytes()),
            self.execution_mode,
            self.prefetched_instruction_fetch_count - 1,
        ))
    }

    fn matches(
        self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> bool {
        self.execution_mode == execution_mode && self.next_instruction_address == instruction_address && self.prefetched_instruction_fetch_count != 0
    }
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

        self.total_cycle_count = self
            .total_cycle_count
            .checked_add(refill_cycle_count)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count overflowed"))?;
        self.instruction_fetch_pending = false;
        self.game_pak_prefetch_state = None;
        self.previous_data_access = None;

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

        let access_cycle_count = if self.instruction_fetch_pending && self.consume_game_pak_prefetched_fetch(register_bank, address, access_width) {
            base_access_cycle_count(access_source)
        } else {
            access_cycle_count(register_bank, address, access_width, access_source, access_kind)
        };
        self.total_cycle_count = self
            .total_cycle_count
            .checked_add(access_cycle_count)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count overflowed"))?;

        if self.instruction_fetch_pending {
            self.instruction_fetch_pending = false;
            self.previous_data_access = None;
        } else {
            self.record_game_pak_prefetch_overlap(register_bank, address, access_cycle_count);
            self.previous_data_access = Some(GbaMachineArm7tdmiRecordedAccess::new(address, access_width)?);
        }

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

    fn record_game_pak_prefetch_overlap(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        accessed_address: u32,
        access_cycle_count: u32,
    ) {
        if accessed_address >= GBA_GAME_PAK_START_ADDRESS {
            return;
        }

        let waitstate_control = register_bank.waitstate_control_register();
        if !waitstate_control.game_pak_prefetch_enabled() {
            self.game_pak_prefetch_state = None;
            return;
        }

        if game_pak_waitstate_slot_for_address(self.current_instruction_address).is_none() {
            return;
        }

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
            return;
        }

        let additional_prefetched_fetch_count =
            (access_cycle_count / sequential_fetch_cycle_count).min(u32::from(prefetch_capacity_instruction_fetch_count(self.current_execution_mode)));
        if additional_prefetched_fetch_count == 0 {
            return;
        }

        let current_prefetched_fetch_count = match self.game_pak_prefetch_state {
            Some(game_pak_prefetch_state)
                if game_pak_prefetch_state.execution_mode == self.current_execution_mode
                    && game_pak_prefetch_state.next_instruction_address == next_instruction_address =>
            {
                game_pak_prefetch_state.prefetched_instruction_fetch_count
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
    }
}

fn access_cycle_count(
    register_bank: &GbaIoRegisterBank,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_source: GbaMachineArm7tdmiAccessSource,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    base_access_cycle_count(access_source) + waitstate_cycle_count(register_bank, address, access_width, access_kind)
}

const fn base_access_cycle_count(access_source: GbaMachineArm7tdmiAccessSource) -> u32 {
    match access_source {
        GbaMachineArm7tdmiAccessSource::InstructionFetch => 1,
        GbaMachineArm7tdmiAccessSource::DataLoad => 2,
        GbaMachineArm7tdmiAccessSource::DataStore => 1,
    }
}

fn instruction_fetch_access_cycle_count(
    register_bank: &GbaIoRegisterBank,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    access_cycle_count(
        register_bank,
        address,
        access_width,
        GbaMachineArm7tdmiAccessSource::InstructionFetch,
        access_kind,
    )
}

const fn instruction_fetch_access_width(execution_mode: ArmExecutionMode) -> Arm7tdmiMemoryAccessWidth {
    match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    }
}

fn waitstate_cycle_count(
    register_bank: &GbaIoRegisterBank,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    let waitstate_control = register_bank.waitstate_control_register();
    let sequential = access_kind == GbaMachineArm7tdmiAccessKind::Sequential;

    match region_index_for_address(address) {
        0x0 => 0,
        0x2 => {
            if access_width == Arm7tdmiMemoryAccessWidth::Word {
                5
            } else {
                2
            }
        }
        0x3 | 0x4 => 0,
        0x5 | 0x6 => {
            if access_width == Arm7tdmiMemoryAccessWidth::Word {
                1
            } else {
                0
            }
        }
        0x7 => 0,
        0x8 | 0x9 => game_pak_waitstate_cycle_count(waitstate_control, GbaGamePakWaitstateSlot::WaitState0, access_width, sequential),
        0xA | 0xB => game_pak_waitstate_cycle_count(waitstate_control, GbaGamePakWaitstateSlot::WaitState1, access_width, sequential),
        0xC | 0xD => game_pak_waitstate_cycle_count(waitstate_control, GbaGamePakWaitstateSlot::WaitState2, access_width, sequential),
        0xE | 0xF => {
            if access_width == Arm7tdmiMemoryAccessWidth::Word {
                u32::from(waitstate_control.sram_word_cycles())
            } else {
                u32::from(waitstate_control.sram_halfword_cycles())
            }
        }
        _ => 0,
    }
}

fn game_pak_waitstate_cycle_count(
    waitstate_control: emulation_gba_io::GbaWaitstateControl,
    slot: GbaGamePakWaitstateSlot,
    access_width: Arm7tdmiMemoryAccessWidth,
    sequential: bool,
) -> u32 {
    if access_width == Arm7tdmiMemoryAccessWidth::Word {
        u32::from(waitstate_control.rom_word_cycles(slot, sequential))
    } else {
        u32::from(waitstate_control.rom_halfword_cycles(slot, sequential))
    }
}

const fn prefetch_capacity_instruction_fetch_count(execution_mode: ArmExecutionMode) -> u8 {
    match execution_mode {
        ArmExecutionMode::Arm => 4,
        ArmExecutionMode::Thumb => 8,
    }
}

const fn game_pak_waitstate_slot_for_address(address: u32) -> Option<GbaGamePakWaitstateSlot> {
    match region_index_for_address(address) {
        0x8 | 0x9 => Some(GbaGamePakWaitstateSlot::WaitState0),
        0xA | 0xB => Some(GbaGamePakWaitstateSlot::WaitState1),
        0xC | 0xD => Some(GbaGamePakWaitstateSlot::WaitState2),
        _ => None,
    }
}

const fn region_index_for_address(address: u32) -> u8 {
    ((address >> 24) & 0xF) as u8
}

#[cfg(test)]
mod tests {
    use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
    use emulation_arm_core::ArmExecutionMode;
    use emulation_gba_io::{GBA_IO_REGISTER_WAITCNT_OFFSET, GbaIoRegisterBank};

    use super::{GbaMachineArm7tdmiFetchKind, GbaMachineArm7tdmiInstructionCycleCounter};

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

        assert_eq!(timing_outcome.total_cycle_count(), 11);
        assert_eq!(
            timing_outcome.game_pak_prefetch_state(),
            Some(super::GbaMachineArm7tdmiGamePakPrefetchState::new(0x0800_0002, ArmExecutionMode::Thumb, 3))
        );
    }
}
