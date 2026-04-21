mod interrupt_wait;
mod low_power;
mod register_reset;
mod soft_reset;
mod sound;

use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode};
use emulation_gba_io::GbaIoRegisterBank;

use super::GbaMachine;
use crate::gba_machine::arm7tdmi_timing::{GbaMachineArm7tdmiAccessKind, GbaMachineArm7tdmiAccessSource, access_cycle_count_for_register_bank};
use crate::gba_machine::{
    GbaMachineHleFixedReturnTimingCacheEntry, GbaMachineHleFixedReturnTimingCacheKey, GbaMachineSoundDriverGetJumpListTimingCacheEntry,
    GbaMachineSoundDriverGetJumpListTimingCacheKey,
};
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

const GBA_BIOS_REGION_REPRESENTATIVE_ADDRESS: u32 = 0x0000_0000;
const HLE_SOFTWARE_INTERRUPT_FIXED_RETURN_OVERHEAD_CYCLE_COUNT: u32 = 45;
const GBA_CPU_SET_FILL_CONTROL_MASK: u32 = 0x0100_0000;
const GBA_CPU_SET_WORD_TRANSFER_CONTROL_MASK: u32 = 0x0400_0000;
const GBA_CPU_SET_TRANSFER_UNIT_COUNT_MASK: u32 = 0x000F_FFFF;
const GBA_CPU_SET_STACK_TRANSFER_WORD_COUNT: u32 = 3;
const GBA_CPU_FAST_SET_STACK_TRANSFER_WORD_COUNT: u32 = 8;
const GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT: u32 = 8;

impl GbaMachine {
    pub(in crate::gba_machine) fn estimate_hle_software_interrupt_extra_cycle_count(
        &mut self,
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
            self.estimate_memory_transfer_hle_software_interrupt_extra_cycle_count(execution_mode, instruction_address, software_interrupt)?
        {
            return Ok(Some(cycle_count));
        }

        if let Some(cycle_count) = self.estimate_affine_hle_software_interrupt_extra_cycle_count(execution_mode, instruction_address, software_interrupt)? {
            return Ok(Some(cycle_count));
        }

        if let Some(cycle_count) =
            self.estimate_interrupt_wait_hle_software_interrupt_extra_cycle_count(execution_mode, instruction_address, software_interrupt)?
        {
            return Ok(Some(cycle_count));
        }

        if let Some(cycle_count) = self.estimate_low_power_hle_software_interrupt_extra_cycle_count(execution_mode, instruction_address, software_interrupt)? {
            return Ok(Some(cycle_count));
        }

        if let Some(cycle_count) =
            self.estimate_sound_driver_hle_software_interrupt_extra_cycle_count(execution_mode, instruction_address, software_interrupt)?
        {
            return Ok(Some(cycle_count));
        }

        if let Some(cycle_count) =
            self.estimate_register_ram_reset_hle_software_interrupt_extra_cycle_count(execution_mode, instruction_address, software_interrupt)?
        {
            return Ok(Some(cycle_count));
        }

        if let Some(cycle_count) = self.estimate_soft_reset_hle_software_interrupt_extra_cycle_count(execution_mode, instruction_address, software_interrupt)? {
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
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) -> Result<u32, DolrusError> {
        let cached_entry = self.hle_fixed_return_timing_cache;
        let (cache_key, cycle_count) = self.memory_map.with_io_register_bank(|register_bank| {
            let cache_key = fixed_hle_software_interrupt_return_timing_cache_key(register_bank, execution_mode, instruction_address);
            let cycle_count = if cached_entry.is_some_and(|entry| entry.key == cache_key) {
                cached_entry
                    .expect("cached HLE fixed return timing entry should exist")
                    .cycle_count
            } else {
                estimate_fixed_hle_software_interrupt_return_cycle_count_for_state(register_bank, execution_mode, instruction_address)
            };

            Ok((cache_key, cycle_count))
        })?;
        self.hle_fixed_return_timing_cache = Some(GbaMachineHleFixedReturnTimingCacheEntry { cycle_count, key: cache_key });

        Ok(cycle_count)
    }

    fn estimate_memory_transfer_hle_software_interrupt_extra_cycle_count(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<Option<u32>, DolrusError> {
        let stack_pointer = self
            .arm7tdmi_register_file
            .read_register(ARM_STACK_POINTER_REGISTER_INDEX)?;
        let fixed_return_cycle_count = self.estimate_fixed_hle_software_interrupt_return_cycle_count(execution_mode, instruction_address)?;
        self.memory_map
            .with_io_register_bank(|register_bank| match software_interrupt {
                GbaMachineHleSoftwareInterrupt::CpuFastSet {
                    control,
                    destination_address,
                    source_address,
                } => estimate_cpu_fast_set_extra_cycle_count_for_state(
                    register_bank,
                    fixed_return_cycle_count,
                    stack_pointer,
                    source_address,
                    destination_address,
                    control,
                )
                .map(Some),
                GbaMachineHleSoftwareInterrupt::CpuSet {
                    control,
                    destination_address,
                    source_address,
                } => estimate_cpu_set_extra_cycle_count_for_state(
                    register_bank,
                    fixed_return_cycle_count,
                    stack_pointer,
                    source_address,
                    destination_address,
                    control,
                )
                .map(Some),
                _ => Ok(None),
            })
    }

    fn estimate_sound_driver_hle_software_interrupt_extra_cycle_count(
        &mut self,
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
        let fixed_return_cycle_count = self.estimate_fixed_hle_software_interrupt_return_cycle_count(execution_mode, instruction_address)?;
        let cached_entry = self.sound_driver_get_jump_list_timing_cache;
        let (cache_key, cycle_count) = self.memory_map.with_io_register_bank(|register_bank| {
            let cache_key = sound_driver_get_jump_list_timing_cache_key(register_bank, execution_mode, instruction_address, stack_pointer, destination_address);
            let cycle_count = if cached_entry.is_some_and(|entry| entry.key == cache_key) {
                cached_entry
                    .expect("cached SoundDriverGetJumpList timing entry should exist")
                    .cycle_count
            } else {
                sound::estimate_sound_driver_get_jump_list_extra_cycle_count_for_state(
                    register_bank,
                    fixed_return_cycle_count,
                    stack_pointer,
                    destination_address,
                )?
            };

            Ok((cache_key, cycle_count))
        })?;
        self.sound_driver_get_jump_list_timing_cache = Some(GbaMachineSoundDriverGetJumpListTimingCacheEntry { cycle_count, key: cache_key });

        Ok(Some(cycle_count))
    }

    fn estimate_low_power_hle_software_interrupt_extra_cycle_count(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<Option<u32>, DolrusError> {
        let fixed_return_cycle_count = self.estimate_fixed_hle_software_interrupt_return_cycle_count(execution_mode, instruction_address)?;
        self.memory_map
            .with_io_register_bank(|register_bank| match software_interrupt {
                GbaMachineHleSoftwareInterrupt::CustomHalt { .. } => {
                    low_power::estimate_custom_halt_extra_cycle_count_for_state(register_bank, fixed_return_cycle_count).map(Some)
                }
                GbaMachineHleSoftwareInterrupt::Halt => low_power::estimate_halt_extra_cycle_count_for_state(register_bank, fixed_return_cycle_count).map(Some),
                GbaMachineHleSoftwareInterrupt::Stop => low_power::estimate_stop_extra_cycle_count_for_state(register_bank, fixed_return_cycle_count).map(Some),
                _ => Ok(None),
            })
    }

    fn estimate_interrupt_wait_hle_software_interrupt_extra_cycle_count(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<Option<u32>, DolrusError> {
        let enters_halt_state = self.pending_no_bios_intr_wait_interrupt_mask.is_some();
        let fixed_return_cycle_count = self.estimate_fixed_hle_software_interrupt_return_cycle_count(execution_mode, instruction_address)?;

        self.memory_map
            .with_io_register_bank(|register_bank| match software_interrupt {
                GbaMachineHleSoftwareInterrupt::IntrWait { discard_existing, .. } => {
                    interrupt_wait::estimate_intr_wait_extra_cycle_count_for_state(register_bank, fixed_return_cycle_count, discard_existing, enters_halt_state)
                        .map(Some)
                }
                GbaMachineHleSoftwareInterrupt::VBlankIntrWait => {
                    interrupt_wait::estimate_intr_wait_extra_cycle_count_for_state(register_bank, fixed_return_cycle_count, true, enters_halt_state).map(Some)
                }
                _ => Ok(None),
            })
    }

    fn estimate_register_ram_reset_hle_software_interrupt_extra_cycle_count(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<Option<u32>, DolrusError> {
        let GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags } = software_interrupt else {
            return Ok(None);
        };
        let fixed_return_cycle_count = self.estimate_fixed_hle_software_interrupt_return_cycle_count(execution_mode, instruction_address)?;

        self.memory_map.with_io_register_bank(|register_bank| {
            register_reset::estimate_register_ram_reset_extra_cycle_count_for_state(register_bank, fixed_return_cycle_count, reset_flags).map(Some)
        })
    }

    fn estimate_soft_reset_hle_software_interrupt_extra_cycle_count(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<Option<u32>, DolrusError> {
        let GbaMachineHleSoftwareInterrupt::SoftReset = software_interrupt else {
            return Ok(None);
        };
        let fixed_return_cycle_count = self.estimate_fixed_hle_software_interrupt_return_cycle_count(execution_mode, instruction_address)?;

        self.memory_map.with_io_register_bank(|register_bank| {
            soft_reset::estimate_soft_reset_extra_cycle_count_for_state(register_bank, fixed_return_cycle_count).map(Some)
        })
    }

    fn estimate_affine_hle_software_interrupt_extra_cycle_count(
        &mut self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<Option<u32>, DolrusError> {
        let fixed_return_cycle_count = self.estimate_fixed_hle_software_interrupt_return_cycle_count(execution_mode, instruction_address)?;
        self.memory_map
            .with_io_register_bank(|register_bank| match software_interrupt {
                GbaMachineHleSoftwareInterrupt::BgAffineSet {
                    source_address,
                    destination_address,
                    transform_count,
                } => estimate_bg_affine_set_extra_cycle_count_for_state(
                    register_bank,
                    fixed_return_cycle_count,
                    source_address,
                    destination_address,
                    transform_count,
                )
                .map(Some),
                GbaMachineHleSoftwareInterrupt::ObjAffineSet {
                    source_address,
                    destination_address,
                    transform_count,
                    destination_stride,
                } => estimate_obj_affine_set_extra_cycle_count_for_state(
                    register_bank,
                    fixed_return_cycle_count,
                    source_address,
                    destination_address,
                    transform_count,
                    destination_stride,
                )
                .map(Some),
                _ => Ok(None),
            })
    }
}

const fn uses_fixed_hle_software_interrupt_return_timing(software_interrupt: GbaMachineHleSoftwareInterrupt) -> bool {
    matches!(
        software_interrupt,
        GbaMachineHleSoftwareInterrupt::BitUnPack { .. }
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
    )
}

fn estimate_fixed_hle_software_interrupt_return_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> u32 {
    let immediate_load_cycle_count = access_cycle_count_for_register_bank(
        register_bank,
        instruction_address,
        Arm7tdmiMemoryAccessWidth::Halfword,
        GbaMachineArm7tdmiAccessSource::InstructionFetch,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    );

    let return_access_width = match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    };
    let return_nonsequential_fetch_cycle_count = access_cycle_count_for_register_bank(
        register_bank,
        instruction_address,
        return_access_width,
        GbaMachineArm7tdmiAccessSource::InstructionFetch,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    );
    let return_sequential_fetch_cycle_count = access_cycle_count_for_register_bank(
        register_bank,
        instruction_address,
        return_access_width,
        GbaMachineArm7tdmiAccessSource::InstructionFetch,
        GbaMachineArm7tdmiAccessKind::Sequential,
    );

    HLE_SOFTWARE_INTERRUPT_FIXED_RETURN_OVERHEAD_CYCLE_COUNT
        + immediate_load_cycle_count
        + return_nonsequential_fetch_cycle_count
        + return_sequential_fetch_cycle_count
}

fn estimate_cpu_set_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    fixed_return_cycle_count: u32,
    stack_pointer: u32,
    source_address: u32,
    destination_address: u32,
    control: u32,
) -> Result<u32, DolrusError> {
    let fill_operation = control & GBA_CPU_SET_FILL_CONTROL_MASK != 0;
    let word_transfer = control & GBA_CPU_SET_WORD_TRANSFER_CONTROL_MASK != 0;
    let transfer_access_width = if word_transfer {
        Arm7tdmiMemoryAccessWidth::Word
    } else {
        Arm7tdmiMemoryAccessWidth::Halfword
    };
    let transfer_unit_count = control & GBA_CPU_SET_TRANSFER_UNIT_COUNT_MASK;
    let aligned_source_address = source_address & !transfer_access_width.byte_count().wrapping_sub(1);
    let aligned_destination_address = destination_address & !transfer_access_width.byte_count().wrapping_sub(1);
    let additional_instruction_fetch_count = match (fill_operation, word_transfer) {
        (true, true) => 14u32
            .checked_add(
                transfer_unit_count
                    .checked_mul(3)
                    .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet word fill instruction fetch count overflowed"))?,
            )
            .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet word fill instruction fetch count overflowed"))?,
        (true, false) => 16u32
            .checked_add(
                transfer_unit_count
                    .checked_mul(3)
                    .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet halfword fill instruction fetch count overflowed"))?,
            )
            .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet halfword fill instruction fetch count overflowed"))?,
        (false, true) => 13u32
            .checked_add(
                transfer_unit_count
                    .checked_mul(4)
                    .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet word copy instruction fetch count overflowed"))?,
            )
            .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet word copy instruction fetch count overflowed"))?,
        (false, false) => 12u32
            .checked_add(
                transfer_unit_count
                    .checked_mul(4)
                    .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet halfword copy instruction fetch count overflowed"))?,
            )
            .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet halfword copy instruction fetch count overflowed"))?,
    };
    let mut cycle_count = fixed_return_cycle_count;
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        checked_bios_instruction_fetch_cycle_count(register_bank, additional_instruction_fetch_count, "CpuSet")?,
        "CpuSet BIOS instruction fetches",
    )?;
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        block_transfer_body_cycle_count(
            register_bank,
            stack_pointer,
            GbaMachineArm7tdmiAccessSource::DataStore,
            GBA_CPU_SET_STACK_TRANSFER_WORD_COUNT,
        )?,
        "CpuSet stack push",
    )?;
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        block_transfer_body_cycle_count(
            register_bank,
            stack_pointer,
            GbaMachineArm7tdmiAccessSource::DataLoad,
            GBA_CPU_SET_STACK_TRANSFER_WORD_COUNT,
        )?,
        "CpuSet stack pop",
    )?;

    if word_transfer {
        if fill_operation {
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                block_transfer_body_cycle_count(register_bank, aligned_source_address, GbaMachineArm7tdmiAccessSource::DataLoad, 1)?,
                "CpuSet word fill source load",
            )?;
            for transfer_unit_index in 0..transfer_unit_count {
                let store_address = checked_transfer_cycle_address(
                    aligned_destination_address,
                    transfer_unit_index
                        .checked_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())
                        .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet word fill destination overflowed"))?,
                    "CpuSet word fill destination",
                )?;
                cycle_count = checked_add_hle_software_interrupt_cycle_count(
                    cycle_count,
                    block_transfer_body_cycle_count(register_bank, store_address, GbaMachineArm7tdmiAccessSource::DataStore, 1)?,
                    "CpuSet word fill destination store",
                )?;
            }
        } else {
            for transfer_unit_index in 0..transfer_unit_count {
                let byte_offset = transfer_unit_index
                    .checked_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())
                    .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet word copy offset overflowed"))?;
                let load_address = checked_transfer_cycle_address(aligned_source_address, byte_offset, "CpuSet word copy source")?;
                let store_address = checked_transfer_cycle_address(aligned_destination_address, byte_offset, "CpuSet word copy destination")?;
                cycle_count = checked_add_hle_software_interrupt_cycle_count(
                    cycle_count,
                    block_transfer_body_cycle_count(register_bank, load_address, GbaMachineArm7tdmiAccessSource::DataLoad, 1)?,
                    "CpuSet word copy source load",
                )?;
                cycle_count = checked_add_hle_software_interrupt_cycle_count(
                    cycle_count,
                    block_transfer_body_cycle_count(register_bank, store_address, GbaMachineArm7tdmiAccessSource::DataStore, 1)?,
                    "CpuSet word copy destination store",
                )?;
            }
        }
    } else if fill_operation {
        cycle_count = checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            access_cycle_count_for_register_bank(
                register_bank,
                aligned_source_address,
                Arm7tdmiMemoryAccessWidth::Halfword,
                GbaMachineArm7tdmiAccessSource::DataLoad,
                GbaMachineArm7tdmiAccessKind::NonSequential,
            ),
            "CpuSet halfword fill source load",
        )?;
        for transfer_unit_index in 0..transfer_unit_count {
            let store_address = checked_transfer_cycle_address(
                aligned_destination_address,
                transfer_unit_index
                    .checked_mul(Arm7tdmiMemoryAccessWidth::Halfword.byte_count())
                    .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet halfword fill destination overflowed"))?,
                "CpuSet halfword fill destination",
            )?;
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                access_cycle_count_for_register_bank(
                    register_bank,
                    store_address,
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    GbaMachineArm7tdmiAccessSource::DataStore,
                    GbaMachineArm7tdmiAccessKind::NonSequential,
                ),
                "CpuSet halfword fill destination store",
            )?;
        }
    } else {
        for transfer_unit_index in 0..transfer_unit_count {
            let byte_offset = transfer_unit_index
                .checked_mul(Arm7tdmiMemoryAccessWidth::Halfword.byte_count())
                .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuSet halfword copy offset overflowed"))?;
            let load_address = checked_transfer_cycle_address(aligned_source_address, byte_offset, "CpuSet halfword copy source")?;
            let store_address = checked_transfer_cycle_address(aligned_destination_address, byte_offset, "CpuSet halfword copy destination")?;
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                access_cycle_count_for_register_bank(
                    register_bank,
                    load_address,
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    GbaMachineArm7tdmiAccessSource::DataLoad,
                    GbaMachineArm7tdmiAccessKind::NonSequential,
                ),
                "CpuSet halfword copy source load",
            )?;
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                access_cycle_count_for_register_bank(
                    register_bank,
                    store_address,
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    GbaMachineArm7tdmiAccessSource::DataStore,
                    GbaMachineArm7tdmiAccessKind::NonSequential,
                ),
                "CpuSet halfword copy destination store",
            )?;
        }
    }

    Ok(cycle_count)
}

fn estimate_cpu_fast_set_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    fixed_return_cycle_count: u32,
    stack_pointer: u32,
    source_address: u32,
    destination_address: u32,
    control: u32,
) -> Result<u32, DolrusError> {
    let fill_operation = control & GBA_CPU_SET_FILL_CONTROL_MASK != 0;
    let transfer_word_count = round_up_cpu_fast_set_transfer_word_count(control & GBA_CPU_SET_TRANSFER_UNIT_COUNT_MASK)?;
    let transfer_block_count = transfer_word_count / GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT;
    let aligned_source_address = source_address & !0x3;
    let aligned_destination_address = destination_address & !0x3;
    let additional_instruction_fetch_count = if fill_operation {
        16u32
            .checked_add(
                transfer_block_count
                    .checked_mul(3)
                    .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuFastSet fill instruction fetch count overflowed"))?,
            )
            .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuFastSet fill instruction fetch count overflowed"))?
    } else {
        7u32.checked_add(
            transfer_block_count
                .checked_mul(4)
                .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuFastSet copy instruction fetch count overflowed"))?,
        )
        .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuFastSet copy instruction fetch count overflowed"))?
    };
    let mut cycle_count = fixed_return_cycle_count;
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        checked_bios_instruction_fetch_cycle_count(register_bank, additional_instruction_fetch_count, "CpuFastSet")?,
        "CpuFastSet BIOS instruction fetches",
    )?;
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        block_transfer_body_cycle_count(
            register_bank,
            stack_pointer,
            GbaMachineArm7tdmiAccessSource::DataStore,
            GBA_CPU_FAST_SET_STACK_TRANSFER_WORD_COUNT,
        )?,
        "CpuFastSet stack push",
    )?;
    cycle_count = checked_add_hle_software_interrupt_cycle_count(
        cycle_count,
        block_transfer_body_cycle_count(
            register_bank,
            stack_pointer,
            GbaMachineArm7tdmiAccessSource::DataLoad,
            GBA_CPU_FAST_SET_STACK_TRANSFER_WORD_COUNT,
        )?,
        "CpuFastSet stack pop",
    )?;

    if fill_operation {
        cycle_count = checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            access_cycle_count_for_register_bank(
                register_bank,
                aligned_source_address,
                Arm7tdmiMemoryAccessWidth::Word,
                GbaMachineArm7tdmiAccessSource::DataLoad,
                GbaMachineArm7tdmiAccessKind::NonSequential,
            ),
            "CpuFastSet fill source load",
        )?;
        for transfer_block_index in 0..transfer_block_count {
            let block_store_address = checked_transfer_cycle_address(
                aligned_destination_address,
                transfer_block_index
                    .checked_mul(GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT * 4)
                    .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuFastSet fill destination overflowed"))?,
                "CpuFastSet fill destination",
            )?;
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                block_transfer_body_cycle_count(
                    register_bank,
                    block_store_address,
                    GbaMachineArm7tdmiAccessSource::DataStore,
                    GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT,
                )?,
                "CpuFastSet fill destination store",
            )?;
        }
    } else {
        for transfer_block_index in 0..transfer_block_count {
            let block_byte_offset = transfer_block_index
                .checked_mul(GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT * 4)
                .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuFastSet copy offset overflowed"))?;
            let block_load_address = checked_transfer_cycle_address(aligned_source_address, block_byte_offset, "CpuFastSet copy source")?;
            let block_store_address = checked_transfer_cycle_address(aligned_destination_address, block_byte_offset, "CpuFastSet copy destination")?;
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                block_transfer_body_cycle_count(
                    register_bank,
                    block_load_address,
                    GbaMachineArm7tdmiAccessSource::DataLoad,
                    GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT,
                )?,
                "CpuFastSet copy source load",
            )?;
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                block_transfer_body_cycle_count(
                    register_bank,
                    block_store_address,
                    GbaMachineArm7tdmiAccessSource::DataStore,
                    GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT,
                )?,
                "CpuFastSet copy destination store",
            )?;
        }
    }

    Ok(cycle_count)
}

fn estimate_bg_affine_set_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    fixed_return_cycle_count: u32,
    source_address: u32,
    destination_address: u32,
    transform_count: u32,
) -> Result<u32, DolrusError> {
    let mut cycle_count = fixed_return_cycle_count;
    let mut current_source_address = source_address;
    let mut current_destination_address = destination_address;

    for _transform_index in 0..transform_count {
        cycle_count = checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            nonsequential_access_cycle_count(
                register_bank,
                current_source_address,
                Arm7tdmiMemoryAccessWidth::Word,
                GbaMachineArm7tdmiAccessSource::DataLoad,
            ),
            "BgAffineSet source origin x load",
        )?;
        cycle_count = checked_add_hle_software_interrupt_cycle_count(
            cycle_count,
            nonsequential_access_cycle_count(
                register_bank,
                checked_transfer_cycle_address(current_source_address, 4, "BgAffineSet source origin y")?,
                Arm7tdmiMemoryAccessWidth::Word,
                GbaMachineArm7tdmiAccessSource::DataLoad,
            ),
            "BgAffineSet source origin y load",
        )?;
        for source_halfword_offset in [8, 10, 12, 14, 16] {
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                nonsequential_access_cycle_count(
                    register_bank,
                    checked_transfer_cycle_address(current_source_address, source_halfword_offset, "BgAffineSet source halfword")?,
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    GbaMachineArm7tdmiAccessSource::DataLoad,
                ),
                "BgAffineSet source parameter load",
            )?;
        }

        for destination_halfword_offset in [0, 2, 4, 6] {
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                nonsequential_access_cycle_count(
                    register_bank,
                    checked_transfer_cycle_address(current_destination_address, destination_halfword_offset, "BgAffineSet destination halfword")?,
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    GbaMachineArm7tdmiAccessSource::DataStore,
                ),
                "BgAffineSet destination matrix store",
            )?;
        }

        for destination_word_offset in [8, 12] {
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                nonsequential_access_cycle_count(
                    register_bank,
                    checked_transfer_cycle_address(current_destination_address, destination_word_offset, "BgAffineSet destination word")?,
                    Arm7tdmiMemoryAccessWidth::Word,
                    GbaMachineArm7tdmiAccessSource::DataStore,
                ),
                "BgAffineSet destination translation store",
            )?;
        }

        current_source_address = checked_transfer_cycle_address(current_source_address, 20, "BgAffineSet source advance")?;
        current_destination_address = checked_transfer_cycle_address(current_destination_address, 16, "BgAffineSet destination advance")?;
    }

    Ok(cycle_count)
}

fn estimate_obj_affine_set_extra_cycle_count_for_state(
    register_bank: &GbaIoRegisterBank,
    fixed_return_cycle_count: u32,
    source_address: u32,
    destination_address: u32,
    transform_count: u32,
    destination_stride: u32,
) -> Result<u32, DolrusError> {
    let mut cycle_count = fixed_return_cycle_count;
    let mut current_source_address = source_address;
    let mut current_destination_address = destination_address;
    let destination_entry_byte_count = destination_stride
        .checked_mul(4)
        .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt ObjAffineSet destination entry byte count overflowed"))?;

    for _transform_index in 0..transform_count {
        for source_halfword_offset in [0, 2, 4] {
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                nonsequential_access_cycle_count(
                    register_bank,
                    checked_transfer_cycle_address(current_source_address, source_halfword_offset, "ObjAffineSet source halfword")?,
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    GbaMachineArm7tdmiAccessSource::DataLoad,
                ),
                "ObjAffineSet source parameter load",
            )?;
        }

        for stride_multiplier in [0, 1, 2, 3] {
            let destination_offset = destination_stride
                .checked_mul(stride_multiplier)
                .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt ObjAffineSet destination offset overflowed"))?;
            cycle_count = checked_add_hle_software_interrupt_cycle_count(
                cycle_count,
                nonsequential_access_cycle_count(
                    register_bank,
                    checked_transfer_cycle_address(current_destination_address, destination_offset, "ObjAffineSet destination halfword")?,
                    Arm7tdmiMemoryAccessWidth::Halfword,
                    GbaMachineArm7tdmiAccessSource::DataStore,
                ),
                "ObjAffineSet destination matrix store",
            )?;
        }

        current_source_address = checked_transfer_cycle_address(current_source_address, 8, "ObjAffineSet source advance")?;
        current_destination_address =
            checked_transfer_cycle_address(current_destination_address, destination_entry_byte_count, "ObjAffineSet destination advance")?;
    }

    Ok(cycle_count)
}

fn bios_instruction_fetch_cycle_count(register_bank: &GbaIoRegisterBank) -> u32 {
    let _ = register_bank;
    let _ = GBA_BIOS_REGION_REPRESENTATIVE_ADDRESS;
    1
}

fn bios_literal_load_cycle_count(register_bank: &GbaIoRegisterBank) -> u32 {
    let _ = register_bank;
    let _ = GBA_BIOS_REGION_REPRESENTATIVE_ADDRESS;
    2
}

fn checked_bios_instruction_fetch_cycle_count(
    register_bank: &GbaIoRegisterBank,
    instruction_fetch_count: u32,
    software_interrupt_label: &str,
) -> Result<u32, DolrusError> {
    instruction_fetch_count
        .checked_mul(bios_instruction_fetch_cycle_count(register_bank))
        .ok_or_else(|| {
            DolrusError::new(format!(
                "gba machine HLE software interrupt {software_interrupt_label} instruction fetch cycle count overflowed"
            ))
        })
}

fn nonsequential_access_cycle_count(
    register_bank: &GbaIoRegisterBank,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    access_source: GbaMachineArm7tdmiAccessSource,
) -> u32 {
    access_cycle_count_for_register_bank(register_bank, address, access_width, access_source, GbaMachineArm7tdmiAccessKind::NonSequential)
}

fn block_transfer_body_cycle_count(
    register_bank: &GbaIoRegisterBank,
    representative_address: u32,
    access_source: GbaMachineArm7tdmiAccessSource,
    transfer_word_count: u32,
) -> Result<u32, DolrusError> {
    let nonsequential_access_cycle_count = access_cycle_count_for_register_bank(
        register_bank,
        representative_address,
        Arm7tdmiMemoryAccessWidth::Word,
        access_source,
        GbaMachineArm7tdmiAccessKind::NonSequential,
    );
    let sequential_access_cycle_count = access_cycle_count_for_register_bank(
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

fn round_up_cpu_fast_set_transfer_word_count(transfer_word_count: u32) -> Result<u32, DolrusError> {
    if transfer_word_count == 0 {
        return Ok(0);
    }

    let rounded_transfer_word_count = transfer_word_count
        .checked_add(GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT - 1)
        .ok_or_else(|| DolrusError::new("gba machine HLE software interrupt CpuFastSet transfer word count overflowed"))?;
    Ok(rounded_transfer_word_count & !(GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT - 1))
}

fn checked_transfer_cycle_address(
    address: u32,
    byte_offset: u32,
    address_label: &str,
) -> Result<u32, DolrusError> {
    address
        .checked_add(byte_offset)
        .ok_or_else(|| DolrusError::new(format!("gba machine HLE software interrupt {address_label} overflowed")))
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

fn fixed_hle_software_interrupt_return_timing_cache_key(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> GbaMachineHleFixedReturnTimingCacheKey {
    GbaMachineHleFixedReturnTimingCacheKey {
        execution_mode,
        instruction_region_index: ((instruction_address >> 24) & 0x0F) as u8,
        waitstate_control_raw: register_bank.waitstate_control(),
        ewram_halfword_waitstate_cycles: register_bank.ewram_halfword_waitstate_cycles(),
    }
}

fn sound_driver_get_jump_list_timing_cache_key(
    register_bank: &GbaIoRegisterBank,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    stack_pointer: u32,
    destination_address: u32,
) -> GbaMachineSoundDriverGetJumpListTimingCacheKey {
    GbaMachineSoundDriverGetJumpListTimingCacheKey {
        fixed_return_key: fixed_hle_software_interrupt_return_timing_cache_key(register_bank, execution_mode, instruction_address),
        stack_pointer_region_index: region_index_for_address(stack_pointer),
        destination_region_index: region_index_for_address(destination_address),
    }
}

const fn region_index_for_address(address: u32) -> u8 {
    ((address >> 24) & 0x0F) as u8
}
