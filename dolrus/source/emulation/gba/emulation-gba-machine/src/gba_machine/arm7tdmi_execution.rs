use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth, try_execute_arm7tdmi_arm_opcode, try_execute_arm7tdmi_thumb_opcode};
use emulation_arm_core::{
    ARM_GENERAL_REGISTER_COUNT, ARM_LINK_REGISTER_INDEX, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister,
    ArmRegisterFile,
};
use emulation_arm_interpreter::{ArmExceptionKind, should_execute_arm_opcode};
use emulation_gba_firmware::GbaFirmwareHleSoftwareInterrupt;

use super::GbaMachine;
use super::arm7tdmi_timing::{
    GbaMachineArm7tdmiFetchKind, arm_instruction_multiply_wait_cycle_count, arm_instruction_register_shift_wait_cycle_count,
    thumb_instruction_multiply_wait_cycle_count, thumb_instruction_register_shift_wait_cycle_count,
};
use super::hle_software_interrupt::arithmetic_helpers::hle_arithmetic_extra_cycle_count;
use crate::gba_machine_arm7tdmi_instruction_step::{GbaMachineArm7tdmiInstructionExecutionOutcome, GbaMachineArm7tdmiInstructionStep};
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

const ARM_BLOCK_DATA_TRANSFER_CLASS_MASK: u32 = 0x0E00_0000;
const ARM_BLOCK_DATA_TRANSFER_CLASS_BITS: u32 = 0x0800_0000;
const GBA_BIOS_END_ADDRESS: u32 = 0x0000_3FFF;
const THUMB_BLOCK_DATA_TRANSFER_CLASS_MASK: u16 = 0xF000;
const THUMB_BLOCK_DATA_TRANSFER_CLASS_BITS: u16 = 0xC000;
const THUMB_PUSH_POP_CLASS_MASK: u16 = 0xF600;
const THUMB_PUSH_POP_CLASS_BITS: u16 = 0xB400;

impl GbaMachine {
    fn latch_external_bios_prefetch_after_bios_control_transfer(
        &mut self,
        instruction_address: u32,
    ) -> Result<(), DolrusError> {
        if !is_bios_address(instruction_address) {
            return Ok(());
        }

        let target_execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let target_instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, target_execution_mode)?;
        if is_bios_address(target_instruction_address) {
            return Ok(());
        }

        let access_width = access_width_for_execution_mode(target_execution_mode);
        let prefetched_instruction_address = target_instruction_address.wrapping_add(target_execution_mode.instruction_width_bytes());
        let prefetched_instruction_bits = self
            .memory_map
            .load(prefetched_instruction_address, access_width)?;
        self.memory_map
            .latch_bios_prefetch_word(prefetched_instruction_bits)
    }

    pub const fn arm7tdmi_register_file(&self) -> &ArmRegisterFile {
        &self.arm7tdmi_register_file
    }

    #[cfg(test)]
    pub(crate) fn with_arm7tdmi_register_file_mut<ResultValue>(
        &mut self,
        callback: impl FnOnce(&mut ArmRegisterFile) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        callback(&mut self.arm7tdmi_register_file)
    }

    pub(crate) fn execute_next_arm7tdmi_instruction(&mut self) -> Result<GbaMachineArm7tdmiInstructionStep, DolrusError> {
        let fetch_kind = if self.arm7tdmi_next_instruction_fetch_is_sequential {
            GbaMachineArm7tdmiFetchKind::Sequential
        } else {
            GbaMachineArm7tdmiFetchKind::NonSequential
        };
        let previous_general_register_values = general_register_values_for_diagnostics(&self.arm7tdmi_register_file)?;
        let instruction_sequence_number = self
            .arm7tdmi_execution_diagnostics
            .begin_instruction(&previous_general_register_values);
        let previous_program_status_register = self.arm7tdmi_register_file.program_status_register();
        let previous_saved_program_status_register = self.arm7tdmi_register_file.saved_program_status_register().ok();
        let bios_loaded = self.memory_map.bios_loaded()?;
        let game_pak_prefetch_state = self.arm7tdmi_game_pak_prefetch_state;
        let current_execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let current_instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, current_execution_mode)?;
        self.arm7tdmi_sequential_fetch_queue
            .ensure_primed(&mut self.memory_map, current_execution_mode, current_instruction_address);
        let prefetched_opcode_bits = self
            .arm7tdmi_sequential_fetch_queue
            .current_opcode_bits(current_execution_mode, current_instruction_address);
        let execution_result = self.with_arm7tdmi_execution_context(|register_file, memory| {
            let execution_mode = register_file.program_status_register().execution_mode();
            let instruction_address = instruction_address_for_execution(register_file, execution_mode)?;
            memory.begin_instruction_cycle_counting(fetch_kind, instruction_address, execution_mode, game_pak_prefetch_state);

            let (opcode_bits, execution_outcome) = match execution_mode {
                ArmExecutionMode::Arm => {
                    let fetched_opcode_bits = memory.load(instruction_address, Arm7tdmiMemoryAccessWidth::Word)?;
                    let opcode_bits = prefetched_opcode_bits.unwrap_or(fetched_opcode_bits);
                    let mut wait_cycle_count = arm_instruction_register_shift_wait_cycle_count(register_file, opcode_bits).unwrap_or(0);
                    wait_cycle_count =
                        accumulate_internal_wait_cycles(wait_cycle_count, arm_instruction_multiply_wait_cycle_count(register_file, opcode_bits)?)?;
                    if arm_opcode_is_block_data_transfer(opcode_bits) {
                        memory.buffer_block_transfer_prefetch_overlap();
                    }
                    let pending_hle_software_interrupt = decode_hle_arm_software_interrupt(bios_loaded, register_file, opcode_bits)?;
                    let execution_outcome = if let Some(pending_hle_software_interrupt) = pending_hle_software_interrupt {
                        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(pending_hle_software_interrupt)
                    } else {
                        try_execute_arm7tdmi_arm_opcode(register_file, memory, opcode_bits)?
                            .map(GbaMachineArm7tdmiInstructionExecutionOutcome::Arm)
                            .ok_or_else(|| unsupported_opcode_error(execution_mode, instruction_address, opcode_bits))?
                    };
                    if wait_cycle_count != 0 {
                        memory.record_prefetchable_wait_cycles(wait_cycle_count)?;
                    }
                    (opcode_bits, execution_outcome)
                }
                ArmExecutionMode::Thumb => {
                    let fetched_opcode_bits = memory.load(instruction_address, Arm7tdmiMemoryAccessWidth::Halfword)?;
                    let opcode_bits = prefetched_opcode_bits.unwrap_or(fetched_opcode_bits);
                    let mut wait_cycle_count = thumb_instruction_register_shift_wait_cycle_count(opcode_bits as u16).unwrap_or(0);
                    wait_cycle_count = accumulate_internal_wait_cycles(
                        wait_cycle_count,
                        thumb_instruction_multiply_wait_cycle_count(register_file, opcode_bits as u16)?,
                    )?;
                    if thumb_opcode_is_block_data_transfer(opcode_bits as u16) {
                        memory.buffer_block_transfer_prefetch_overlap();
                    }
                    let pending_hle_software_interrupt = decode_hle_thumb_software_interrupt(bios_loaded, register_file, opcode_bits as u16);
                    let execution_outcome = if let Some(pending_hle_software_interrupt) = pending_hle_software_interrupt {
                        GbaMachineArm7tdmiInstructionExecutionOutcome::HleSoftwareInterrupt(pending_hle_software_interrupt)
                    } else {
                        try_execute_arm7tdmi_thumb_opcode(register_file, memory, opcode_bits as u16)?
                            .map(GbaMachineArm7tdmiInstructionExecutionOutcome::Thumb)
                            .ok_or_else(|| unsupported_opcode_error(execution_mode, instruction_address, opcode_bits))?
                    };
                    if wait_cycle_count != 0 {
                        memory.record_prefetchable_wait_cycles(wait_cycle_count)?;
                    }
                    (opcode_bits, execution_outcome)
                }
            };

            if let Some(block_transfer_timing) = execution_outcome.block_transfer_timing() {
                memory.record_block_data_transfer_timing_correction(block_transfer_timing.load_operation(), block_transfer_timing.transfer_word_count())?;
            }

            if execution_outcome.requires_data_access_fetch_penalty() {
                memory.record_data_access_fetch_penalty()?;
            }

            if !execution_outcome.writes_program_counter() {
                advance_program_counter_for_sequential_execution(register_file, execution_mode)?;
            } else {
                let target_execution_mode = register_file.program_status_register().execution_mode();
                let target_instruction_address = instruction_address_for_execution(register_file, target_execution_mode)?;
                memory.record_control_transfer_pipeline_refill(target_instruction_address, target_execution_mode)?;
            }
            let timing_outcome = memory.finish_instruction_cycle_counting()?;
            let audio_mmio_replay_plan = memory.finish_instruction_audio_mmio_replay_plan();

            Ok((
                GbaMachineArm7tdmiInstructionStep::new(
                    timing_outcome.total_cycle_count(),
                    execution_mode,
                    instruction_address,
                    opcode_bits,
                    execution_outcome,
                    audio_mmio_replay_plan,
                ),
                timing_outcome.game_pak_prefetch_state(),
            ))
        });
        self.arm7tdmi_execution_diagnostics.finish_instruction();
        let (mut instruction_step, game_pak_prefetch_state) = match execution_result {
            Ok(execution_outcome) => execution_outcome,
            Err(error) => return Err(DolrusError::new(self.decorate_arm7tdmi_execution_error(error.message()))),
        };
        self.arm7tdmi_game_pak_prefetch_state = game_pak_prefetch_state;
        self.arm7tdmi_next_instruction_fetch_is_sequential = true;
        if instruction_step.writes_program_counter() {
            self.latch_external_bios_prefetch_after_bios_control_transfer(instruction_step.instruction_address())?;
            self.arm7tdmi_sequential_fetch_queue.clear();
            let target_execution_mode = self
                .arm7tdmi_register_file
                .program_status_register()
                .execution_mode();
            if let Ok(target_instruction_address) = instruction_address_for_execution(&self.arm7tdmi_register_file, target_execution_mode) {
                self.arm7tdmi_execution_diagnostics.record_control_transfer(
                    instruction_step.execution_mode(),
                    instruction_step.instruction_address(),
                    instruction_step.opcode_bits(),
                    target_execution_mode,
                    target_instruction_address,
                );
            }
        } else {
            self.arm7tdmi_sequential_fetch_queue
                .advance_after_sequential_execution(&mut self.memory_map, instruction_step.execution_mode(), instruction_step.instruction_address());
        }
        if let Some(pending_hle_software_interrupt) = instruction_step.hle_software_interrupt() {
            let additional_hle_cycle_count = hle_arithmetic_extra_cycle_count(pending_hle_software_interrupt);
            synthesize_hle_software_interrupt_exception_state(
                &mut self.arm7tdmi_register_file,
                previous_program_status_register,
                previous_general_register_values[ARM_PROGRAM_COUNTER_REGISTER_INDEX],
            )?;
            self.arm7tdmi_execution_diagnostics.record_software_interrupt(
                instruction_step.execution_mode(),
                instruction_step.instruction_address(),
                pending_hle_software_interrupt,
            );
            self.arm7tdmi_execution_diagnostics
                .begin_hle_software_interrupt(
                    instruction_step.execution_mode(),
                    instruction_step.instruction_address(),
                    pending_hle_software_interrupt,
                );
            let hle_result = self.apply_hle_software_interrupt(pending_hle_software_interrupt);
            self.arm7tdmi_execution_diagnostics
                .clear_active_hle_software_interrupt();
            hle_result?;
            if let Some(additional_hle_cycle_count) = additional_hle_cycle_count {
                instruction_step.try_add_cycle_count(additional_hle_cycle_count)?;
            }
        }
        let current_program_status_register = self.arm7tdmi_register_file.program_status_register();
        let current_saved_program_status_register = self.arm7tdmi_register_file.saved_program_status_register().ok();
        self.arm7tdmi_execution_diagnostics
            .record_program_status_register_change(
                instruction_step.execution_mode(),
                instruction_step.instruction_address(),
                instruction_step.opcode_bits(),
                previous_program_status_register.bits(),
                current_program_status_register.bits(),
                previous_saved_program_status_register.map(|saved_program_status_register| saved_program_status_register.bits()),
                current_saved_program_status_register.map(|saved_program_status_register| saved_program_status_register.bits()),
            );
        let current_general_register_values = general_register_values_for_diagnostics(&self.arm7tdmi_register_file)?;
        self.arm7tdmi_execution_diagnostics.record_register_changes(
            instruction_sequence_number,
            instruction_step.execution_mode(),
            instruction_step.instruction_address(),
            instruction_step.opcode_bits(),
            instruction_step.hle_software_interrupt(),
            &previous_general_register_values,
            &current_general_register_values,
        );

        Ok(instruction_step)
    }
}

fn decode_hle_arm_software_interrupt(
    bios_loaded: bool,
    register_file: &ArmRegisterFile,
    opcode_bits: u32,
) -> Result<Option<GbaMachineHleSoftwareInterrupt>, DolrusError> {
    if bios_loaded || !should_execute_arm_opcode(opcode_bits, register_file.program_status_register()) {
        return Ok(None);
    }

    Ok(GbaFirmwareHleSoftwareInterrupt::decode_arm_opcode(opcode_bits)
        .map(|software_interrupt| map_firmware_hle_software_interrupt(software_interrupt, register_file)))
}

fn decode_hle_thumb_software_interrupt(
    bios_loaded: bool,
    register_file: &ArmRegisterFile,
    opcode_bits: u16,
) -> Option<GbaMachineHleSoftwareInterrupt> {
    if bios_loaded {
        return None;
    }

    GbaFirmwareHleSoftwareInterrupt::decode_thumb_opcode(opcode_bits)
        .map(|software_interrupt| map_firmware_hle_software_interrupt(software_interrupt, register_file))
}

fn map_firmware_hle_software_interrupt(
    software_interrupt: GbaFirmwareHleSoftwareInterrupt,
    register_file: &ArmRegisterFile,
) -> GbaMachineHleSoftwareInterrupt {
    match software_interrupt {
        GbaFirmwareHleSoftwareInterrupt::ArcTan => GbaMachineHleSoftwareInterrupt::ArcTan {
            input: register_file.read_register(0).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::ArcTan2 => GbaMachineHleSoftwareInterrupt::ArcTan2 {
            x: register_file.read_register(0).unwrap_or(0),
            y: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::BgAffineSet => GbaMachineHleSoftwareInterrupt::BgAffineSet {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
            transform_count: register_file.read_register(2).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::BitUnPack => GbaMachineHleSoftwareInterrupt::BitUnPack {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
            info_address: register_file.read_register(2).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::CustomHalt => GbaMachineHleSoftwareInterrupt::CustomHalt {
            halt_control: register_file.read_register(2).unwrap_or(0) as u8,
        },
        GbaFirmwareHleSoftwareInterrupt::CpuFastSet => GbaMachineHleSoftwareInterrupt::CpuFastSet {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
            control: register_file.read_register(2).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::CpuSet => GbaMachineHleSoftwareInterrupt::CpuSet {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
            control: register_file.read_register(2).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::Div => GbaMachineHleSoftwareInterrupt::Div {
            numerator: register_file.read_register(0).unwrap_or(0),
            denominator: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::DivArm => GbaMachineHleSoftwareInterrupt::DivArm {
            numerator: register_file.read_register(1).unwrap_or(0),
            denominator: register_file.read_register(0).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::Diff16BitUnFilter => GbaMachineHleSoftwareInterrupt::Diff16BitUnFilter {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::Diff8BitUnFilterVram => GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterVram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::Diff8BitUnFilterWram => GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterWram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::GetBiosChecksum => GbaMachineHleSoftwareInterrupt::GetBiosChecksum,
        GbaFirmwareHleSoftwareInterrupt::Halt => GbaMachineHleSoftwareInterrupt::Halt,
        GbaFirmwareHleSoftwareInterrupt::HuffUnComp => GbaMachineHleSoftwareInterrupt::HuffUnComp {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::IntrWait => GbaMachineHleSoftwareInterrupt::IntrWait {
            discard_existing: register_file.read_register(0).unwrap_or(0) != 0,
            interrupt_mask: register_file.read_register(1).unwrap_or(0) as u16,
        },
        GbaFirmwareHleSoftwareInterrupt::Lz77UnCompVram => GbaMachineHleSoftwareInterrupt::Lz77UnCompVram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::Lz77UnCompWram => GbaMachineHleSoftwareInterrupt::Lz77UnCompWram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::MidiKey2Freq => GbaMachineHleSoftwareInterrupt::MidiKey2Freq {
            key_argument_address: register_file.read_register(0).unwrap_or(0),
            pitch: register_file.read_register(1).unwrap_or(0),
            fractional_key: register_file.read_register(2).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::MultiBoot => GbaMachineHleSoftwareInterrupt::MultiBoot,
        GbaFirmwareHleSoftwareInterrupt::ObjAffineSet => GbaMachineHleSoftwareInterrupt::ObjAffineSet {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
            transform_count: register_file.read_register(2).unwrap_or(0),
            destination_stride: register_file.read_register(3).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::RegisterRamReset => GbaMachineHleSoftwareInterrupt::RegisterRamReset {
            reset_flags: register_file.read_register(0).unwrap_or(0) as u8,
        },
        GbaFirmwareHleSoftwareInterrupt::RlUnCompVram => GbaMachineHleSoftwareInterrupt::RlUnCompVram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::RlUnCompWram => GbaMachineHleSoftwareInterrupt::RlUnCompWram {
            source_address: register_file.read_register(0).unwrap_or(0),
            destination_address: register_file.read_register(1).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::SoundChannelClear => GbaMachineHleSoftwareInterrupt::SoundChannelClear,
        GbaFirmwareHleSoftwareInterrupt::SoundBias => GbaMachineHleSoftwareInterrupt::SoundBias {
            bias_level: register_file.read_register(0).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::SoundDriverGetJumpList => GbaMachineHleSoftwareInterrupt::SoundDriverGetJumpList {
            destination_address: register_file.read_register(0).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::SoundDriverInit => GbaMachineHleSoftwareInterrupt::SoundDriverInit,
        GbaFirmwareHleSoftwareInterrupt::SoundDriverMain => GbaMachineHleSoftwareInterrupt::SoundDriverMain,
        GbaFirmwareHleSoftwareInterrupt::SoundDriverMode => GbaMachineHleSoftwareInterrupt::SoundDriverMode,
        GbaFirmwareHleSoftwareInterrupt::SoundDriverVsync => GbaMachineHleSoftwareInterrupt::SoundDriverVsync,
        GbaFirmwareHleSoftwareInterrupt::SoundDriverVsyncOff => GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOff,
        GbaFirmwareHleSoftwareInterrupt::SoundDriverVsyncOn => GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOn,
        GbaFirmwareHleSoftwareInterrupt::SoftReset => GbaMachineHleSoftwareInterrupt::SoftReset,
        GbaFirmwareHleSoftwareInterrupt::Stop => GbaMachineHleSoftwareInterrupt::Stop,
        GbaFirmwareHleSoftwareInterrupt::MusicPlayerContinue => GbaMachineHleSoftwareInterrupt::MusicPlayerContinue,
        GbaFirmwareHleSoftwareInterrupt::MusicPlayerFadeOut => GbaMachineHleSoftwareInterrupt::MusicPlayerFadeOut,
        GbaFirmwareHleSoftwareInterrupt::MusicPlayerOpen => GbaMachineHleSoftwareInterrupt::MusicPlayerOpen,
        GbaFirmwareHleSoftwareInterrupt::MusicPlayerStart => GbaMachineHleSoftwareInterrupt::MusicPlayerStart,
        GbaFirmwareHleSoftwareInterrupt::MusicPlayerStop => GbaMachineHleSoftwareInterrupt::MusicPlayerStop,
        GbaFirmwareHleSoftwareInterrupt::HardReset => GbaMachineHleSoftwareInterrupt::HardReset,
        GbaFirmwareHleSoftwareInterrupt::Sqrt => GbaMachineHleSoftwareInterrupt::Sqrt {
            input: register_file.read_register(0).unwrap_or(0),
        },
        GbaFirmwareHleSoftwareInterrupt::VBlankIntrWait => GbaMachineHleSoftwareInterrupt::VBlankIntrWait,
    }
}

fn instruction_address_for_execution(
    register_file: &ArmRegisterFile,
    execution_mode: ArmExecutionMode,
) -> Result<u32, DolrusError> {
    let biased_program_counter = register_file.read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?;
    let pipeline_bias = execution_mode.instruction_width_bytes().wrapping_mul(2);

    Ok(biased_program_counter.wrapping_sub(pipeline_bias))
}

fn general_register_values_for_diagnostics(register_file: &ArmRegisterFile) -> Result<[u32; ARM_GENERAL_REGISTER_COUNT], DolrusError> {
    let mut general_register_values = [0; ARM_GENERAL_REGISTER_COUNT];
    for (register_index, register_value) in general_register_values.iter_mut().enumerate() {
        *register_value = register_file.read_register(register_index)?;
    }

    Ok(general_register_values)
}

fn synthesize_hle_software_interrupt_exception_state(
    register_file: &mut ArmRegisterFile,
    caller_program_status_register: ArmProgramStatusRegister,
    caller_program_counter: u32,
) -> Result<(), DolrusError> {
    let current_program_status_register = register_file.program_status_register();
    let current_privilege_mode = current_program_status_register.try_privilege_mode()?;
    if current_privilege_mode == ArmPrivilegeMode::Supervisor {
        register_file.set_saved_program_status_register(caller_program_status_register)?;
        return register_file.write_register(
            ARM_LINK_REGISTER_INDEX,
            ArmExceptionKind::SoftwareInterrupt.return_link_register_value(caller_program_counter, caller_program_status_register.execution_mode()),
        );
    }

    register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
    register_file.set_saved_program_status_register(caller_program_status_register)?;
    register_file.write_register(
        ARM_LINK_REGISTER_INDEX,
        ArmExceptionKind::SoftwareInterrupt.return_link_register_value(caller_program_counter, caller_program_status_register.execution_mode()),
    )?;
    register_file.apply_cpsr(current_program_status_register)
}

fn advance_program_counter_for_sequential_execution(
    register_file: &mut ArmRegisterFile,
    execution_mode: ArmExecutionMode,
) -> Result<(), DolrusError> {
    let next_program_counter = register_file
        .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)?
        .wrapping_add(execution_mode.instruction_width_bytes());
    register_file.write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, next_program_counter)
}

fn accumulate_internal_wait_cycles(
    current_wait_cycle_count: u32,
    additional_wait_cycle_count: Option<u32>,
) -> Result<u32, DolrusError> {
    let Some(additional_wait_cycle_count) = additional_wait_cycle_count else {
        return Ok(current_wait_cycle_count);
    };

    current_wait_cycle_count
        .checked_add(additional_wait_cycle_count)
        .ok_or_else(|| DolrusError::new("gba machine ARM7TDMI internal wait cycle count overflowed"))
}

fn unsupported_opcode_error(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
) -> DolrusError {
    let opcode_width_hex_digits = match execution_mode {
        ArmExecutionMode::Arm => 8,
        ArmExecutionMode::Thumb => 4,
    };

    DolrusError::new(format!(
        "gba machine ARM7TDMI does not yet support {:?} opcode 0x{:0opcode_width_hex_digits$X} at instruction address 0x{instruction_address:08X}",
        execution_mode, opcode_bits
    ))
}

const fn arm_opcode_is_block_data_transfer(opcode_bits: u32) -> bool {
    opcode_bits & ARM_BLOCK_DATA_TRANSFER_CLASS_MASK == ARM_BLOCK_DATA_TRANSFER_CLASS_BITS
}

const fn access_width_for_execution_mode(execution_mode: ArmExecutionMode) -> Arm7tdmiMemoryAccessWidth {
    match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    }
}

const fn thumb_opcode_is_block_data_transfer(opcode_bits: u16) -> bool {
    opcode_bits & THUMB_BLOCK_DATA_TRANSFER_CLASS_MASK == THUMB_BLOCK_DATA_TRANSFER_CLASS_BITS
        || opcode_bits & THUMB_PUSH_POP_CLASS_MASK == THUMB_PUSH_POP_CLASS_BITS
}

const fn is_bios_address(address: u32) -> bool {
    address <= GBA_BIOS_END_ADDRESS
}
