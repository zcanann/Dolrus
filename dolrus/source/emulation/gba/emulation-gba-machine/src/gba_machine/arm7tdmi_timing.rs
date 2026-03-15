use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::{GbaGamePakWaitstateSlot, GbaIoRegisterBank};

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
pub(crate) struct GbaMachineArm7tdmiInstructionCycleCounter {
    fetch_kind: GbaMachineArm7tdmiFetchKind,
    instruction_fetch_pending: bool,
    previous_data_access: Option<GbaMachineArm7tdmiRecordedAccess>,
    total_cycle_count: u32,
}

impl GbaMachineArm7tdmiInstructionCycleCounter {
    pub(crate) const fn new(fetch_kind: GbaMachineArm7tdmiFetchKind) -> Self {
        Self {
            fetch_kind,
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
        self.previous_data_access = None;

        Ok(())
    }

    pub(crate) const fn total_cycle_count(self) -> u32 {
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

        let access_cycle_count = access_cycle_count(register_bank, address, access_width, access_source, access_kind);
        self.total_cycle_count = self
            .total_cycle_count
            .checked_add(access_cycle_count)
            .ok_or_else(|| DolrusError::new("GBA ARM7TDMI instruction cycle count overflowed"))?;

        if self.instruction_fetch_pending {
            self.instruction_fetch_pending = false;
            self.previous_data_access = None;
        } else {
            self.previous_data_access = Some(GbaMachineArm7tdmiRecordedAccess::new(address, access_width)?);
        }

        Ok(())
    }
}

fn access_cycle_count(
    register_bank: &GbaIoRegisterBank,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_source: GbaMachineArm7tdmiAccessSource,
    access_kind: GbaMachineArm7tdmiAccessKind,
) -> u32 {
    let base_cycle_count = match access_source {
        GbaMachineArm7tdmiAccessSource::InstructionFetch => 1,
        GbaMachineArm7tdmiAccessSource::DataLoad => 2,
        GbaMachineArm7tdmiAccessSource::DataStore => 1,
    };

    base_cycle_count + waitstate_cycle_count(register_bank, address, access_width, access_kind)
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
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential);

        cycle_counter
            .record_load(&register_bank, 0x0200_00C0, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        assert_eq!(cycle_counter.total_cycle_count(), 6);
    }

    #[test]
    fn counts_waitcnt_adjusted_game_pak_fetch_cycles() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
            .unwrap();
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::NonSequential);

        cycle_counter
            .record_load(&register_bank, 0x0800_0000, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap();

        assert_eq!(cycle_counter.total_cycle_count(), 6);
    }

    #[test]
    fn counts_control_transfer_pipeline_refill_cycles_for_arm_game_pak_targets() {
        let mut register_bank = GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_WAITCNT_OFFSET), 0x0414)
            .unwrap();
        let mut cycle_counter = GbaMachineArm7tdmiInstructionCycleCounter::new(GbaMachineArm7tdmiFetchKind::Sequential);

        cycle_counter
            .record_control_transfer_pipeline_refill(&register_bank, 0x0800_0000, ArmExecutionMode::Arm)
            .unwrap();

        assert_eq!(cycle_counter.total_cycle_count(), 10);
    }
}
