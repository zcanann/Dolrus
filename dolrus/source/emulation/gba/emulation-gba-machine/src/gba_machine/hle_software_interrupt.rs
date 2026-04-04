use common_errors::DolrusError;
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

impl GbaMachine {
    pub(super) fn apply_hle_software_interrupt(
        &mut self,
        software_interrupt: GbaMachineHleSoftwareInterrupt,
    ) -> Result<(), DolrusError> {
        match software_interrupt {
            GbaMachineHleSoftwareInterrupt::RegisterRamReset { reset_flags } => self.apply_register_ram_reset(reset_flags),
        }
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
