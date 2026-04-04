use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_audio::GbaAudioController;
use emulation_gba_dma::GbaDmaController;
use emulation_gba_io::GbaIoRegisterBank;
use emulation_gba_memory::GbaMemoryMap;
use emulation_gba_serial::GbaSerialController;
use emulation_gba_timers::GbaTimerController;

use super::{GbaMachine, arm7tdmi_irq_delivery::synchronize_arm7tdmi_irq_entry_delay};
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_EWRAM_END_ADDRESS: u32 = 0x0204_0000;
const GBA_IWRAM_START_ADDRESS: u32 = 0x0300_0000;
const GBA_IWRAM_GENERAL_PURPOSE_END_ADDRESS: u32 = 0x0300_7E00;
const GBA_PALETTE_RAM_START_ADDRESS: u32 = 0x0500_0000;
const GBA_PALETTE_RAM_END_ADDRESS: u32 = 0x0500_0400;
const GBA_VRAM_START_ADDRESS: u32 = 0x0600_0000;
const GBA_VRAM_END_ADDRESS: u32 = 0x0601_8000;
const GBA_OAM_START_ADDRESS: u32 = 0x0700_0000;
const GBA_OAM_END_ADDRESS: u32 = 0x0700_0400;
const GBA_CPU_SET_FILL_CONTROL_MASK: u32 = 0x0100_0000;
const GBA_CPU_SET_WORD_TRANSFER_CONTROL_MASK: u32 = 0x0400_0000;
const GBA_CPU_SET_TRANSFER_UNIT_COUNT_MASK: u32 = 0x000F_FFFF;
const GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT: u32 = 8;
const GBA_CPU_SET_R3_CLOBBER_VALUE: u32 = 0x0000_0170;

impl GbaMachine {
    pub(super) fn apply_hle_software_interrupt(
        &mut self,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<(), DolrusError> {
        match software_interrupt {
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
            GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags } => self.apply_register_ram_reset(reset_flags),
        }
    }

    fn apply_cpu_fast_set(
        &mut self,
        source_address: u32,
        destination_address: u32,
        control: u32,
    ) -> Result<(), DolrusError> {
        let transfer_word_count = round_up_cpu_fast_set_transfer_word_count(control & GBA_CPU_SET_TRANSFER_UNIT_COUNT_MASK)?;
        let aligned_source_address = source_address & !0x3;
        let aligned_destination_address = destination_address & !0x3;

        if control & GBA_CPU_SET_FILL_CONTROL_MASK != 0 {
            let fill_word = self
                .memory_map
                .load(aligned_source_address, Arm7tdmiMemoryAccessWidth::Word)?;
            for transfer_word_index in 0..transfer_word_count {
                let word_address = checked_transfer_address(
                    aligned_destination_address,
                    transfer_word_index.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count()),
                    "CpuFastSet destination",
                )?;
                self.memory_map
                    .store(word_address, Arm7tdmiMemoryAccessWidth::Word, fill_word)?;
            }
            self.arm7tdmi_register_file.write_register(
                1,
                aligned_destination_address.wrapping_add(transfer_word_count.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())),
            )?;
        } else {
            for transfer_word_index in 0..transfer_word_count {
                let byte_offset = transfer_word_index.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count());
                let source_word_address = checked_transfer_address(aligned_source_address, byte_offset, "CpuFastSet source")?;
                let destination_word_address = checked_transfer_address(aligned_destination_address, byte_offset, "CpuFastSet destination")?;
                let copied_word = self
                    .memory_map
                    .load(source_word_address, Arm7tdmiMemoryAccessWidth::Word)?;
                self.memory_map
                    .store(destination_word_address, Arm7tdmiMemoryAccessWidth::Word, copied_word)?;
            }
            self.arm7tdmi_register_file.write_register(
                0,
                aligned_source_address.wrapping_add(transfer_word_count.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())),
            )?;
            self.arm7tdmi_register_file.write_register(
                1,
                aligned_destination_address.wrapping_add(transfer_word_count.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())),
            )?;
        }

        self.arm7tdmi_register_file.write_register(
            2,
            aligned_destination_address.wrapping_add(transfer_word_count.wrapping_mul(Arm7tdmiMemoryAccessWidth::Word.byte_count())),
        )
    }

    fn apply_cpu_set(
        &mut self,
        source_address: u32,
        destination_address: u32,
        control: u32,
    ) -> Result<(), DolrusError> {
        let transfer_unit_count = control & GBA_CPU_SET_TRANSFER_UNIT_COUNT_MASK;
        let transfer_access_width = if control & GBA_CPU_SET_WORD_TRANSFER_CONTROL_MASK != 0 {
            Arm7tdmiMemoryAccessWidth::Word
        } else {
            Arm7tdmiMemoryAccessWidth::Halfword
        };
        let aligned_source_address = source_address & !transfer_access_width.byte_count().wrapping_sub(1);
        let aligned_destination_address = destination_address & !transfer_access_width.byte_count().wrapping_sub(1);

        if control & GBA_CPU_SET_FILL_CONTROL_MASK != 0 {
            let fill_value = self
                .memory_map
                .load(aligned_source_address, transfer_access_width)?;
            for transfer_unit_index in 0..transfer_unit_count {
                let transfer_address = checked_transfer_address(
                    aligned_destination_address,
                    transfer_unit_index.wrapping_mul(transfer_access_width.byte_count()),
                    "CpuSet destination",
                )?;
                self.memory_map
                    .store(transfer_address, transfer_access_width, fill_value)?;
            }
        } else {
            for transfer_unit_index in 0..transfer_unit_count {
                let byte_offset = transfer_unit_index.wrapping_mul(transfer_access_width.byte_count());
                let source_transfer_address = checked_transfer_address(aligned_source_address, byte_offset, "CpuSet source")?;
                let destination_transfer_address = checked_transfer_address(aligned_destination_address, byte_offset, "CpuSet destination")?;
                let copied_value = self
                    .memory_map
                    .load(source_transfer_address, transfer_access_width)?;
                self.memory_map
                    .store(destination_transfer_address, transfer_access_width, copied_value)?;
            }
        }

        if transfer_access_width == Arm7tdmiMemoryAccessWidth::Word {
            let transfer_byte_count = transfer_unit_count.wrapping_mul(transfer_access_width.byte_count());
            let next_destination_address = aligned_destination_address.wrapping_add(transfer_byte_count);
            let next_source_address = if control & GBA_CPU_SET_FILL_CONTROL_MASK != 0 {
                aligned_source_address.wrapping_add(transfer_access_width.byte_count())
            } else {
                aligned_source_address.wrapping_add(transfer_byte_count)
            };
            self.arm7tdmi_register_file
                .write_register(0, next_source_address)?;
            self.arm7tdmi_register_file
                .write_register(1, next_destination_address)?;
        }

        self.arm7tdmi_register_file
            .write_register(3, GBA_CPU_SET_R3_CLOBBER_VALUE)
    }

    fn apply_register_ram_reset(
        &mut self,
        reset_flags: u8,
    ) -> Result<(), DolrusError> {
        if GbaIoRegisterBank::register_ram_reset_clears_work_ram(reset_flags) {
            clear_memory_range(&mut self.memory_map, GBA_EWRAM_START_ADDRESS, GBA_EWRAM_END_ADDRESS)?;
        }
        if GbaIoRegisterBank::register_ram_reset_clears_internal_ram(reset_flags) {
            clear_memory_range(&mut self.memory_map, GBA_IWRAM_START_ADDRESS, GBA_IWRAM_GENERAL_PURPOSE_END_ADDRESS)?;
        }
        if GbaIoRegisterBank::register_ram_reset_clears_palette_ram(reset_flags) {
            clear_memory_range(&mut self.memory_map, GBA_PALETTE_RAM_START_ADDRESS, GBA_PALETTE_RAM_END_ADDRESS)?;
        }
        if GbaIoRegisterBank::register_ram_reset_clears_vram(reset_flags) {
            clear_memory_range(&mut self.memory_map, GBA_VRAM_START_ADDRESS, GBA_VRAM_END_ADDRESS)?;
        }
        if GbaIoRegisterBank::register_ram_reset_clears_oam(reset_flags) {
            clear_memory_range(&mut self.memory_map, GBA_OAM_START_ADDRESS, GBA_OAM_END_ADDRESS)?;
        }

        if GbaIoRegisterBank::register_ram_reset_resets_serial_state(reset_flags) {
            self.serial_controller = GbaSerialController::new();
        }
        if GbaIoRegisterBank::register_ram_reset_resets_sound_state(reset_flags) {
            self.audio_controller = GbaAudioController::new();
            self.audio_dma_bindings = [None; 2];
            self.arm7tdmi_audio_mmio_replay_overrun = None;
        }
        if GbaIoRegisterBank::register_ram_reset_resets_display_and_system_state(reset_flags) {
            self.dma_controller = GbaDmaController::new();
            self.timer_controller = GbaTimerController::new();
            self.arm7tdmi_game_pak_prefetch_state = None;
        }

        self.memory_map.with_io_register_bank_mut(|register_bank| {
            register_bank.apply_register_ram_reset(reset_flags);
            Ok(())
        })?;
        synchronize_arm7tdmi_irq_entry_delay(self)
    }
}

fn round_up_cpu_fast_set_transfer_word_count(transfer_word_count: u32) -> Result<u32, DolrusError> {
    if transfer_word_count == 0 {
        return Ok(0);
    }

    let rounded_transfer_word_count = transfer_word_count
        .checked_add(GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT - 1)
        .ok_or_else(|| DolrusError::new("gba machine CpuFastSet transfer word count overflowed"))?;
    Ok(rounded_transfer_word_count & !(GBA_CPU_FAST_SET_TRANSFER_BLOCK_WORD_COUNT - 1))
}

fn checked_transfer_address(
    base_address: u32,
    byte_offset: u32,
    address_label: &str,
) -> Result<u32, DolrusError> {
    base_address
        .checked_add(byte_offset)
        .ok_or_else(|| DolrusError::new(format!("gba machine {address_label} overflowed during HLE software interrupt execution")))
}

fn clear_memory_range(
    memory_map: &mut GbaMemoryMap,
    start_address: u32,
    end_address: u32,
) -> Result<(), DolrusError> {
    for address in start_address..end_address {
        memory_map.write_u8(address, 0)?;
    }

    Ok(())
}
