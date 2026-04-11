use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::GbaIoRegisterBank;

use super::GbaMachine;
use crate::gba_machine::arm7tdmi_timing::{GbaMachineArm7tdmiAccessKind, GbaMachineArm7tdmiAccessSource, access_cycle_count};
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

const HLE_SOFTWARE_INTERRUPT_FIXED_RETURN_OVERHEAD_CYCLE_COUNT: u32 = 45;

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

fn checked_add_hle_software_interrupt_cycle_count(
    current_cycle_count: u32,
    additional_cycle_count: u32,
    cycle_label: &str,
) -> Result<u32, DolrusError> {
    current_cycle_count
        .checked_add(additional_cycle_count)
        .ok_or_else(|| DolrusError::new(format!("gba machine HLE software interrupt {cycle_label} cycle count overflowed")))
}
