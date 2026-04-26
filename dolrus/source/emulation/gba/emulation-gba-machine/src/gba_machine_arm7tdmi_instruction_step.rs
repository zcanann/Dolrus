use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{
    Arm7tdmiArmBlockDataTransferExecutionOutcome, Arm7tdmiArmOpcodeExecutionOutcome, Arm7tdmiThumbBlockDataTransferExecutionOutcome,
    Arm7tdmiThumbOpcodeExecutionOutcome,
};
use emulation_arm_core::ArmExecutionMode;

use crate::gba_machine::audio_mmio_replay::GbaMachineInstructionAudioMmioReplayPlan;
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiInstructionExecutionOutcome {
    Arm(Arm7tdmiArmOpcodeExecutionOutcome),
    HleSoftwareInterrupt(GbaMachineHleSoftwareInterrupt),
    Thumb(Arm7tdmiThumbOpcodeExecutionOutcome),
    WiiUVirtualConsoleNoOp,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiBlockTransferTiming {
    load_operation: bool,
    transfer_word_count: u8,
}

impl GbaMachineArm7tdmiBlockTransferTiming {
    const fn new(
        load_operation: bool,
        transfer_word_count: u8,
    ) -> Self {
        Self {
            load_operation,
            transfer_word_count,
        }
    }

    pub(crate) const fn load_operation(self) -> bool {
        self.load_operation
    }

    pub(crate) const fn transfer_word_count(self) -> u8 {
        self.transfer_word_count
    }
}

impl GbaMachineArm7tdmiInstructionExecutionOutcome {
    pub(crate) const fn hle_software_interrupt(&self) -> Option<GbaMachineHleSoftwareInterrupt> {
        match self {
            Self::HleSoftwareInterrupt(software_interrupt) => Some(*software_interrupt),
            _ => None,
        }
    }

    pub(crate) const fn writes_program_counter(&self) -> bool {
        match self {
            Self::Arm(execution_outcome) => execution_outcome.writes_program_counter(),
            Self::HleSoftwareInterrupt(_) => false,
            Self::Thumb(execution_outcome) => execution_outcome.writes_program_counter(),
            Self::WiiUVirtualConsoleNoOp => false,
        }
    }

    pub(crate) const fn requires_data_access_fetch_penalty(&self) -> bool {
        match self {
            Self::Arm(execution_outcome) => matches!(
                execution_outcome,
                Arm7tdmiArmOpcodeExecutionOutcome::HalfwordSignedDataTransfer(_)
                    | Arm7tdmiArmOpcodeExecutionOutcome::SingleDataTransfer(_)
                    | Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer(
                        Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple { .. } | Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple { .. },
                    )
            ),
            Self::HleSoftwareInterrupt(_) => false,
            Self::WiiUVirtualConsoleNoOp => false,
            Self::Thumb(execution_outcome) => matches!(
                execution_outcome,
                Arm7tdmiThumbOpcodeExecutionOutcome::LoadStore(_)
                    | Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(
                        Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple { .. }
                            | Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple { .. },
                    )
            ),
        }
    }

    pub(crate) fn block_transfer_timing(&self) -> Option<GbaMachineArm7tdmiBlockTransferTiming> {
        match self {
            Self::Arm(Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer(block_data_transfer_execution_outcome)) => {
                match block_data_transfer_execution_outcome {
                    Arm7tdmiArmBlockDataTransferExecutionOutcome::ConditionFailed => None,
                    Arm7tdmiArmBlockDataTransferExecutionOutcome::StoreMultiple { register_list, .. } => Some(GbaMachineArm7tdmiBlockTransferTiming::new(
                        false,
                        effective_block_transfer_word_count(*register_list),
                    )),
                    Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple { register_list, .. } => Some(GbaMachineArm7tdmiBlockTransferTiming::new(
                        true,
                        effective_block_transfer_word_count(*register_list),
                    )),
                }
            }
            Self::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(block_data_transfer_execution_outcome)) => {
                match block_data_transfer_execution_outcome {
                    Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple { register_list, .. } => Some(GbaMachineArm7tdmiBlockTransferTiming::new(
                        false,
                        effective_block_transfer_word_count(*register_list),
                    )),
                    Arm7tdmiThumbBlockDataTransferExecutionOutcome::LoadMultiple { register_list, .. } => Some(GbaMachineArm7tdmiBlockTransferTiming::new(
                        true,
                        effective_block_transfer_word_count(*register_list),
                    )),
                }
            }
            Self::HleSoftwareInterrupt(_) => None,
            Self::WiiUVirtualConsoleNoOp => None,
            _ => None,
        }
    }
}

fn effective_block_transfer_word_count(register_list: u16) -> u8 {
    if register_list == 0 { 16 } else { register_list.count_ones() as u8 }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiInstructionStep {
    audio_mmio_replay_plan: Option<GbaMachineInstructionAudioMmioReplayPlan>,
    cycle_count: u32,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
    execution_outcome: GbaMachineArm7tdmiInstructionExecutionOutcome,
}

impl GbaMachineArm7tdmiInstructionStep {
    pub(crate) const fn new(
        cycle_count: u32,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        opcode_bits: u32,
        execution_outcome: GbaMachineArm7tdmiInstructionExecutionOutcome,
        audio_mmio_replay_plan: Option<GbaMachineInstructionAudioMmioReplayPlan>,
    ) -> Self {
        Self {
            audio_mmio_replay_plan,
            cycle_count,
            execution_mode,
            instruction_address,
            opcode_bits,
            execution_outcome,
        }
    }

    pub(crate) const fn cycle_count(&self) -> u32 {
        self.cycle_count
    }

    pub(crate) fn try_add_cycle_count(
        &mut self,
        additional_cycle_count: u32,
    ) -> Result<(), DolrusError> {
        self.cycle_count = self
            .cycle_count
            .checked_add(additional_cycle_count)
            .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI instruction cycle count overflowed"))?;

        Ok(())
    }

    pub(crate) const fn audio_mmio_replay_plan(&self) -> Option<&GbaMachineInstructionAudioMmioReplayPlan> {
        self.audio_mmio_replay_plan.as_ref()
    }

    pub(crate) const fn hle_software_interrupt(&self) -> Option<GbaMachineHleSoftwareInterrupt> {
        self.execution_outcome.hle_software_interrupt()
    }

    pub(crate) const fn execution_mode(&self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub(crate) const fn instruction_address(&self) -> u32 {
        self.instruction_address
    }

    pub(crate) const fn opcode_bits(&self) -> u32 {
        self.opcode_bits
    }

    pub(crate) const fn writes_program_counter(&self) -> bool {
        self.execution_outcome.writes_program_counter()
    }

    #[cfg(test)]
    pub(crate) const fn execution_outcome(&self) -> GbaMachineArm7tdmiInstructionExecutionOutcome {
        self.execution_outcome
    }
}

#[cfg(test)]
mod tests {
    use emulation_arm_arm7tdmi::{
        Arm7tdmiArmBlockDataTransferExecutionOutcome, Arm7tdmiArmBlockDataTransferProgramCounterLoad, Arm7tdmiArmOpcodeExecutionOutcome,
        Arm7tdmiThumbBlockDataTransferBaseWriteback, Arm7tdmiThumbBlockDataTransferExecutionOutcome, Arm7tdmiThumbOpcodeExecutionOutcome,
    };
    use emulation_arm_core::{ArmExecutionMode, ArmProgramStatusRegister};

    use super::{GbaMachineArm7tdmiBlockTransferTiming, GbaMachineArm7tdmiInstructionExecutionOutcome};

    #[test]
    fn reports_empty_arm_block_transfer_lists_as_sixteen_word_transfers() {
        let block_transfer_timing = GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(Arm7tdmiArmOpcodeExecutionOutcome::BlockDataTransfer(
            Arm7tdmiArmBlockDataTransferExecutionOutcome::LoadMultiple {
                register_list: 0,
                base_writeback: None,
                used_user_register_bank: false,
                restored_program_status_register: Some(ArmProgramStatusRegister::from_bits(0x0000_001F)),
                loaded_program_counter: Some(Arm7tdmiArmBlockDataTransferProgramCounterLoad {
                    target_instruction_address: 0x0800_0100,
                    target_execution_mode: ArmExecutionMode::Arm,
                }),
            },
        ))
        .block_transfer_timing();

        assert_eq!(block_transfer_timing, Some(GbaMachineArm7tdmiBlockTransferTiming::new(true, 16)));
    }

    #[test]
    fn reports_thumb_store_multiple_transfer_sizes_from_the_register_list() {
        let block_transfer_timing = GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb(Arm7tdmiThumbOpcodeExecutionOutcome::BlockDataTransfer(
            Arm7tdmiThumbBlockDataTransferExecutionOutcome::StoreMultiple {
                register_list: 0x0036,
                base_writeback: Arm7tdmiThumbBlockDataTransferBaseWriteback {
                    register_index: 7,
                    value: 0x0300_0018,
                },
            },
        ))
        .block_transfer_timing();

        assert_eq!(block_transfer_timing, Some(GbaMachineArm7tdmiBlockTransferTiming::new(false, 4)));
    }
}
