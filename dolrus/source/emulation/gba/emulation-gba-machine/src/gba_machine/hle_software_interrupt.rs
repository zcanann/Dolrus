use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
mod affine_helpers;
pub(super) mod arithmetic_helpers;
mod decode;
mod decompression_helpers;
mod hard_reset_helpers;
mod low_power_helpers;
mod memory_access_helpers;
mod memory_transfer_helpers;
mod multiboot_helpers;
mod register_reset_helpers;
mod soft_reset_helpers;
mod sound_helpers;
mod stubbed_call_helpers;
mod timing;

use super::GbaMachine;
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

pub(in crate::gba_machine) use decode::{decode_hle_arm_software_interrupt, decode_hle_thumb_software_interrupt};

pub(super) const GBA_CPU_SET_R3_CLOBBER_VALUE: u32 = 0x0000_0170;

impl GbaMachine {
    fn record_active_hle_work_ram_write(
        &mut self,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        self.arm7tdmi_execution_diagnostics
            .record_active_hle_work_ram_write(access_width, address, value);
    }

    pub(super) fn store_hle_value(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.memory_map.store(address, access_width, value)?;
        self.arm7tdmi_decode_cache
            .invalidate_work_ram_write(address, access_width);
        self.invalidate_arm7tdmi_work_ram_block_store_write(address, access_width);
        self.record_active_hle_work_ram_write(access_width, address, value);
        Ok(())
    }

    pub(super) fn write_hle_byte(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.memory_map.write_u8(address, value)?;
        self.arm7tdmi_decode_cache
            .invalidate_work_ram_write(address, Arm7tdmiMemoryAccessWidth::Byte);
        self.invalidate_arm7tdmi_work_ram_block_store_write(address, Arm7tdmiMemoryAccessWidth::Byte);
        self.record_active_hle_work_ram_write(Arm7tdmiMemoryAccessWidth::Byte, address, u32::from(value));
        Ok(())
    }

    pub(super) fn apply_hle_software_interrupt(
        &mut self,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<(), DolrusError> {
        match software_interrupt {
            GbaMachineHleSoftwareInterrupt::ArcTan { input } => self.apply_arc_tan(input),
            GbaMachineHleSoftwareInterrupt::ArcTan2 { x, y } => self.apply_arc_tan2(x, y),
            GbaMachineHleSoftwareInterrupt::BgAffineSet {
                destination_address,
                source_address,
                transform_count,
            } => self.apply_bg_affine_set(source_address, destination_address, transform_count),
            GbaMachineHleSoftwareInterrupt::BitUnPack {
                destination_address,
                info_address,
                source_address,
            } => self.apply_bit_unpack(source_address, destination_address, info_address),
            GbaMachineHleSoftwareInterrupt::CustomHalt { halt_control } => self.apply_custom_halt(halt_control),
            GbaMachineHleSoftwareInterrupt::CpuFastSet {
                control,
                destination_address,
                source_address,
            } => self.apply_cpu_fast_set(source_address, destination_address, control),
            GbaMachineHleSoftwareInterrupt::CpuSet {
                control,
                destination_address,
                source_address,
            } => self.apply_cpu_set(source_address, destination_address, control),
            GbaMachineHleSoftwareInterrupt::Div { denominator, numerator } => self.apply_division(numerator, denominator),
            GbaMachineHleSoftwareInterrupt::DivArm { denominator, numerator } => self.apply_division(numerator, denominator),
            GbaMachineHleSoftwareInterrupt::Diff16BitUnFilter {
                destination_address,
                source_address,
            } => self.apply_diff_unfilter(
                source_address,
                destination_address,
                Arm7tdmiMemoryAccessWidth::Halfword,
                Arm7tdmiMemoryAccessWidth::Halfword,
            ),
            GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterVram {
                destination_address,
                source_address,
            } => self.apply_diff_unfilter(
                source_address,
                destination_address,
                Arm7tdmiMemoryAccessWidth::Byte,
                Arm7tdmiMemoryAccessWidth::Halfword,
            ),
            GbaMachineHleSoftwareInterrupt::Diff8BitUnFilterWram {
                destination_address,
                source_address,
            } => self.apply_diff_unfilter(
                source_address,
                destination_address,
                Arm7tdmiMemoryAccessWidth::Byte,
                Arm7tdmiMemoryAccessWidth::Byte,
            ),
            GbaMachineHleSoftwareInterrupt::GetBiosChecksum => self.apply_get_bios_checksum(),
            GbaMachineHleSoftwareInterrupt::Halt => self.apply_halt(),
            GbaMachineHleSoftwareInterrupt::HuffUnComp {
                destination_address,
                source_address,
            } => self.apply_huff_uncomp(source_address, destination_address),
            GbaMachineHleSoftwareInterrupt::IntrWait {
                discard_existing,
                interrupt_mask,
            } => self.apply_intr_wait(discard_existing, interrupt_mask),
            GbaMachineHleSoftwareInterrupt::Lz77UnCompVram {
                destination_address,
                source_address,
            } => self.apply_lz77_uncomp(source_address, destination_address, Arm7tdmiMemoryAccessWidth::Halfword),
            GbaMachineHleSoftwareInterrupt::Lz77UnCompWram {
                destination_address,
                source_address,
            } => self.apply_lz77_uncomp(source_address, destination_address, Arm7tdmiMemoryAccessWidth::Byte),
            GbaMachineHleSoftwareInterrupt::MidiKey2Freq {
                fractional_key,
                key_argument_address,
                pitch,
            } => self.apply_midi_key_to_frequency(key_argument_address, pitch, fractional_key),
            GbaMachineHleSoftwareInterrupt::MultiBoot => self.apply_multiboot(),
            GbaMachineHleSoftwareInterrupt::ObjAffineSet {
                destination_address,
                destination_stride,
                source_address,
                transform_count,
            } => self.apply_obj_affine_set(source_address, destination_address, transform_count, destination_stride),
            GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags } => self.apply_register_ram_reset(reset_flags),
            GbaMachineHleSoftwareInterrupt::RlUnCompVram {
                destination_address,
                source_address,
            } => self.apply_rl_uncomp(source_address, destination_address, Arm7tdmiMemoryAccessWidth::Halfword),
            GbaMachineHleSoftwareInterrupt::RlUnCompWram {
                destination_address,
                source_address,
            } => self.apply_rl_uncomp(source_address, destination_address, Arm7tdmiMemoryAccessWidth::Byte),
            GbaMachineHleSoftwareInterrupt::SoundChannelClear => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::SoundBias { bias_level } => self.apply_sound_bias(bias_level),
            GbaMachineHleSoftwareInterrupt::SoundDriverGetJumpList { destination_address } => self.apply_sound_driver_get_jump_list(destination_address),
            GbaMachineHleSoftwareInterrupt::SoundDriverInit => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::SoundDriverMain => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::SoundDriverMode => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::SoundDriverVsync => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOff => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::SoundDriverVsyncOn => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::SoftReset => self.apply_soft_reset(),
            GbaMachineHleSoftwareInterrupt::Stop => self.apply_stop(),
            GbaMachineHleSoftwareInterrupt::MusicPlayerContinue => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::MusicPlayerFadeOut => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::MusicPlayerOpen => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::MusicPlayerStart => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::MusicPlayerStop => self.apply_stubbed_hle_call(),
            GbaMachineHleSoftwareInterrupt::HardReset => self.apply_hard_reset(),
            GbaMachineHleSoftwareInterrupt::Sqrt { input } => self.apply_sqrt(input),
            GbaMachineHleSoftwareInterrupt::VBlankIntrWait => self.apply_vblank_intr_wait(),
        }?;

        self.memory_map
            .latch_hle_software_interrupt_bios_prefetch_word()
    }
}
