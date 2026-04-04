use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_interrupts::GbaInterruptKind;

mod affine_helpers;
mod arithmetic_helpers;
mod decompression_helpers;
mod memory_access_helpers;
mod memory_transfer_helpers;
mod register_reset_helpers;

use super::GbaMachine;
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

pub(super) const GBA_CPU_SET_R3_CLOBBER_VALUE: u32 = 0x0000_0170;

impl GbaMachine {
    fn record_active_hle_work_ram_write(
        &mut self,
        access_width: Arm7tdmiMemoryAccessWidth,
        address: u32,
        value: u32,
    ) {
        let Some((execution_mode, instruction_address, software_interrupt)) = self.arm7tdmi_active_hle_software_interrupt else {
            return;
        };

        self.arm7tdmi_recent_work_ram_write_history
            .record_hle_write(execution_mode, instruction_address, software_interrupt, access_width, address, value);
        self.arm7tdmi_tracked_work_ram_write_history
            .record_hle_write(execution_mode, instruction_address, software_interrupt, access_width, address, value);
    }

    pub(super) fn store_hle_value(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        self.memory_map.store(address, access_width, value)?;
        self.record_active_hle_work_ram_write(access_width, address, value);
        Ok(())
    }

    pub(super) fn write_hle_byte(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        self.memory_map.write_u8(address, value)?;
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
            GbaMachineHleSoftwareInterrupt::Sqrt { input } => self.apply_sqrt(input),
            GbaMachineHleSoftwareInterrupt::VBlankIntrWait => self.apply_intr_wait(true, GbaInterruptKind::VBlank.bit_mask()),
        }
    }
}
