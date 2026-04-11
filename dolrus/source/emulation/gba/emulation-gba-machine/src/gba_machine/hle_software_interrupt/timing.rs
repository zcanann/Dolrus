use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_io::GbaIoRegisterBank;

use super::GbaMachine;
use crate::gba_machine::arm7tdmi_timing::{GbaMachineArm7tdmiAccessKind, GbaMachineArm7tdmiAccessSource, access_cycle_count};
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

const GBA_BIOS_REGION_REPRESENTATIVE_ADDRESS: u32 = 0x0000_0000;
const HLE_SOFTWARE_INTERRUPT_FIXED_RETURN_OVERHEAD_CYCLE_COUNT: u32 = 45;
const SOUND_DRIVER_GET_JUMP_LIST_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT: u32 = 16;
const SOUND_DRIVER_GET_JUMP_LIST_STACK_TRANSFER_WORD_COUNT: u32 = 7;
const SOUND_DRIVER_GET_JUMP_LIST_JUMP_TABLE_TRANSFER_WORD_COUNT: u32 = 8;
const SOUND_DRIVER_GET_JUMP_LIST_JUMP_TABLE_STORE_COUNT: u32 = 4;

impl GbaMachine {
    pub(in crate::gba_machine) fn estimate_hle_software_interrupt_extra_cycle_count(
        &self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<Option<u32>, DolrusError> {
        if let Some(cycle_count) = super::arithmetic_helpers::hle_arithmetic_extra_cycle_count(software_interrupt) {
            return Ok(Some(cycle_count));
        }

        if let Some(cycle_count) = super::decompression_helpers::hle_decompression_extra_cycle_count(self, software_interrupt)? {
            return Ok(Some(cycle_count));
        }

        if let Some(cycle_count) =
            self.estimate_sound_driver_hle_software_interrupt_extra_cycle_count(execution_mode, instruction_address, software_interrupt)?
        {
            return Ok(Some(cycle_count));
        }

        if uses_fixed_hle_software_interrupt_return_timing(software_interrupt) {
            return self
                .estimate_fixed_hle_software_interrupt_return_cycle_count(execution_mode, instruction_address)
                .map(Some);
        }

        Ok(None)
    }

    fn estimate_fixed_hle_software_interrupt_return_cycle_count(
        &self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) -> Result<u32, DolrusError> {
        self.memory_map.with_io_register_bank(|register_bank| {
            estimate_fixed_hle_software_interrupt_return_cycle_count_for_state(register_bank, execution_mode, instruction_address)
        })
    }

    fn estimate_sound_driver_hle_software_interrupt_extra_cycle_count(
        &self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<Option<u32>, DolrusError> {
        let GbaMachineHleSoftwareInterrupt::SoundDriverGetJumpList { destination_address } = software_interrupt else {
            return Ok(None);
        };

        let stack_pointer = self
            .arm7tdmi_register_file
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
        self.memory_map.with_io_register_bank(|register_bank| {
            estimate_sound_driver_get_jump_list_extra_cycle_count_for_state(
                register_bank,
                execution_mode,
                instruction_address,
                stack_pointer,
                destination_address,
            )
            .map(Some)
        })
    }
}

const fn uses_fixed_hle_software_interrupt_return_timing(software_interrupt: GbaMachineHleSoftwareInterrupt) -> bool {
    matches!(
        software_interrupt,
        GbaMachineHleSoftwareInterrupt::BgAffineSet { .. }
            | GbaMachineHleSoftwareInterrupt::BitUnPack { .. }
            | GbaMachineHleSoftwareInterrupt::CustomHalt { .. }
            | GbaMachineHleSoftwareInterrupt::Diff16BitUnFilter { .. }
            | GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterVram { .. }
            | GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterWram { .. }
            | GbaMachineHleSoftwareInterrupt::GetBiosChecksum
            | GbaMachineHleSoftwareInterrupt::HardReset
            | GbaMachineHleSoftwareInterrupt::HuffUnComp { .. }
            | GbaMachineHleSoftwareInterrupt::MidiKey2Freq { .. }
            | GbaMachineHleSoftwareInterrupt::MultiBoot
            | GbaMachineHleSoftwareInterrupt::MusicPlayerContinue
            | GbaMachineHleSoftwareInterrupt::MusicPlayerFadeOut
            | GbaMachineHleSoftwareInterrupt::MusicPlayerOpen
            | GbaMachineHleSoftwareInterrupt::MusicPlayerStart
            | GbaMachineHleSoftwareInterrupt::MusicPlayerStop
            | GbaMachineHleSoftwareInterrupt::ObjAffineSet { .. }
            | GbaMachineHleSoftwareInterrupt::RegisterRamReset { .. }
            | GbaMachineHleSoftwareInterrupt::RlUnCompVram { .. }
            | GbaMachineHleSoftwareInterrupt::RlUnCompWram { .. }
            | GbaMachineHleSoftwareInterrupt::SoftReset
            | GbaMachineHleSoftwareInterrupt::SoundBias { .. }
            | GbaMachineHleSoftwareInterrupt::SoundChannelClear
            | GbaMachineHleSoftwareInterrupt::SoundDriverInit
            | GbaMachineHleSoftwareInterrupt::SoundDriverMain
            | GbaMachineHleSoftwareInterrupt::SoundDriverMode
            | GbaMachineHleSoftwareInterrupt::SoundDriverVsync
            | GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOff
            | GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOn
            | GbaMachineHleSoftwareInterrupt::Stop
    )
}

fn estimate_fixed_hle_software_interrupt_return_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> Result<u32, DolrusError> {
    let mut cycle_count = HLE_SOFTWARE_INTERRUPT_FIXED_RETURN_OVERHEAD_CYCLE_COUNT;
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        access_cycle_count(
            register_bank,
            instruction_address,
            Arm7tdmiMemoryAccessWidth::Halfword,
            GbaMachineArm7tdmiAccessSource::InstructionFetch,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        ),
        "software interrupt immediate load",
    )?;

    let return_access_width = match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    };
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        access_cycle_count(
            register_bank,
            instruction_address,
            return_access_width,
            GbaMachineArm7tdmiAccessSource::InstructionFetch,
            GbaMachineArm7tdmiAccessKind::NonSequential,
        ),
        "return nonsequential fetch",
    )?;
    checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        access_cycle_count(
            register_bank,
            instruction_address,
            return_access_width,
            GbaMachineArm7tdmiAccessSource::InstructionFetch,
            GbaMachineArm7tdmiAccessKind::Sequential,
        ),
        "return sequential fetch",
    )
}

fn estimate_sound_driver_get_jump_list_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    stack_pointer: u32,
    destination_address: u32,
) -> Result<u32, DolrusError> {
    let mut cycle_count = estimate_fixed_hle_software_interrupt_return_cycle_count_for_state(register_bank, execution_mode, instruction_address)?;
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        SOUND_DRIVER_GET_JUMP_LIST_ADDITIONAL_BIOS_INSTRUCTION_FETCH_COUNT
            .checked_mul(bios_instruction_fetch_cycle_count(register_bank))
            .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt SoundDriverGetJumpList instruction fetch cycle count overflowed"))?,
        "SoundDriverGetJumpList BIOS instruction fetches",
    )?;
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        bios_literal_load_cycle_count(register_bank),
        "SoundDriverGetJumpList BIOS literal load",
    )?;
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        block_transfer_body_cycle_count(
            register_bank,
            stack_pointer,
            GbaMachineArm7tdmiAccessSource::DataStore,
            SOUND_DRIVER_GET_JUMP_LIST_STACK_TRANSFER_WORD_COUNT,
        )?,
        "SoundDriverGetJumpList stack push",
    )?;
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        block_transfer_body_cycle_count(
            register_bank,
            stack_pointer,
            GbaMachineArm7tdmiAccessSource::DataLoad,
            SOUND_DRIVER_GET_JUMP_LIST_STACK_TRANSFER_WORD_COUNT,
        )?,
        "SoundDriverGetJumpList stack pop",
    )?;
    for store_index in 0..SOUND_DRIVER_GET_JUMP_LIST_JUMP_TABLE_STORE_COUNT {
        let store_address = destination_address
            .checked_add(store_index * SOUND_DRIVER_GET_JUMP_LIST_JUMP_TABLE_TRANSFER_WORD_COUNT * 4)
            .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt SoundDriverGetJumpList destination overflowed"))?;
        cycle_count = checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            block_transfer_body_cycle_count(
                register_bank,
                store_address,
                GbaMachineArm7tdmiAccessSource::DataStore,
                SOUND_DRIVER_GET_JUMP_LIST_JUMP_TABLE_TRANSFER_WORD_COUNT,
            )?,
            "SoundDriverGetJumpList jump-table store",
        )?;
    }

    Ok(cycle_count)
}

fn bios_instruction_fetch_cycle_count(register_bank: &GbaIoRegisterBank) -> u32 {
    access_cycle_count(
        register_bank,
        GBA_BIOS_REGION_REPRESENTATIVE_ADDRESS,
        Arm7tdmiMemoryAccessWidth::Word,
        GbaMachineArm7tdmiAccessSource::InstructionFetch,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    )
}

fn bios_literal_load_cycle_count(register_bank: &GbaIoRegisterBank) -> u32 {
    access_cycle_count(
        register_bank,
        GBA_BIOS_REGION_REPRESENTATIVE_ADDRESS,
        Arm7tdmiMemoryAccessWidth::Word,
        GbaMachineArm7tdmiAccessSource::DataLoad,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    )
}

fn block_transfer_body_cycle_count(
    register_bank: &GbaIoRegisterBank,
    representative_address: u32,
    access_source: GbaMachineArm7tdmiAccessSource,
    transfer_word_count: u32,
) -> Result<u32, DolrusError> {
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
    let repeated_sequential_body_cycle_count = transfer_word_count
        .checked_add(1)
        .and_then(|word_count| word_count.checked_mul(sequential_access_cycle_count))
        .and_then(|cycle_count| cycle_count.checked_sub(nonsequential_access_cycle_count))
        .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt block-transfer body cycle count overflowed"))?;

    if access_source == GbaMachineArm7tdmiAccessSource::DataStore {
        return Ok(repeated_sequential_body_cycle_count);
    }

    repeated_sequential_body_cycle_count
        .checked_sub(transfer_word_count)
        .and_then(|cycle_count| cycle_count.checked_add(1))
        .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt block-transfer load cycle count overflowed"))
}

fn checked_add_hle_software_interrupt_cycle_count(
    current_cycle_count: u32,
    additional_cycle_count: u32,
    cycle_label: &str,
) -> Result<u32, DolrusError> {
    current_cycle_count
        .checked_add(additional_cycle_count)
        .ok_or_else(|| DolrusError::new(format!("gba machine HLE software interrupt {cycle_label} cycle count overflowed")))
}
