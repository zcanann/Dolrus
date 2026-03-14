use common_errors::DolrusError;
use emulation_gba_audio::GbaAudioController;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaController, GbaDmaTransferTiming};
use emulation_gba_memory::GbaMemoryMap;
use emulation_gba_ppu::GbaPpuController;
use emulation_gba_timers::GbaTimerController;

use crate::GbaMachineStepOutcome;

#[derive(Debug)]
pub struct GbaMachine {
    audio_controller: GbaAudioController,
    dma_controller: GbaDmaController,
    memory_map: GbaMemoryMap,
    ppu_controller: GbaPpuController,
    timer_controller: GbaTimerController,
}

impl GbaMachine {
    pub fn new() -> Result<Self, DolrusError> {
        Ok(Self {
            audio_controller: GbaAudioController::new(),
            dma_controller: GbaDmaController::new(),
            memory_map: GbaMemoryMap::new()?,
            ppu_controller: GbaPpuController::new(),
            timer_controller: GbaTimerController::new(),
        })
    }

    pub fn load_bios_bytes(
        &mut self,
        bios_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.memory_map.load_bios_bytes(bios_bytes)
    }

    pub fn load_cartridge_rom_bytes(
        &mut self,
        rom_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.memory_map.load_cartridge_rom_bytes(rom_bytes)
    }

    pub fn pending_dma_channel(&self) -> Option<GbaDmaChannelId> {
        self.dma_controller.pending_channel()
    }

    pub fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaMachineStepOutcome, DolrusError> {
        let timer_controller = &mut self.timer_controller;
        let memory_map = &mut self.memory_map;
        let timer_step_outcome = memory_map.with_io_register_bank_mut(|register_bank| timer_controller.step(register_bank, elapsed_cycles))?;

        let audio_controller = &mut self.audio_controller;
        let audio_step_outcome =
            memory_map.with_io_register_bank(|register_bank| audio_controller.sample_timer_overflows(register_bank, &timer_step_outcome))?;

        let ppu_controller = &mut self.ppu_controller;
        let ppu_step_outcome = memory_map.with_io_register_bank_mut(|register_bank| ppu_controller.step(register_bank, elapsed_cycles))?;

        let mut step_outcome = GbaMachineStepOutcome::new(ppu_step_outcome, timer_step_outcome, audio_step_outcome);
        request_dma_timing(
            &mut self.dma_controller,
            memory_map,
            GbaDmaTransferTiming::HBlank,
            ppu_step_outcome.hblank_start_count(),
            &mut step_outcome,
        )?;
        request_dma_timing(
            &mut self.dma_controller,
            memory_map,
            GbaDmaTransferTiming::VBlank,
            ppu_step_outcome.vblank_entry_count(),
            &mut step_outcome,
        )?;

        Ok(step_outcome)
    }
}

fn request_dma_timing(
    dma_controller: &mut GbaDmaController,
    memory_map: &GbaMemoryMap,
    timing: GbaDmaTransferTiming,
    trigger_count: u32,
    step_outcome: &mut GbaMachineStepOutcome,
) -> Result<(), DolrusError> {
    if trigger_count == 0 {
        return Ok(());
    }

    memory_map.with_io_register_bank(|register_bank| {
        for _trigger_index in 0..trigger_count {
            if !dma_controller.request_timing(register_bank, timing)? {
                continue;
            }

            match timing {
                GbaDmaTransferTiming::HBlank => step_outcome.record_hblank_dma_activation(),
                GbaDmaTransferTiming::VBlank => step_outcome.record_vblank_dma_activation(),
                GbaDmaTransferTiming::Immediate | GbaDmaTransferTiming::Special => {}
            }
        }

        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use emulation_gba_audio::GbaAudioDirectSoundChannelId;
    use emulation_gba_dma::GbaDmaChannelId;
    use emulation_gba_timers::GbaTimerId;

    use super::GbaMachine;

    const GBA_PPU_HDRAW_CYCLE_COUNT: u32 = 1008;
    const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;

    #[test]
    fn hblank_ppu_edges_activate_hblank_dma_channels() {
        let mut machine = GbaMachine::new().unwrap();
        configure_dma_channel(&mut machine, GbaDmaChannelId::Dma1, 0xA000);

        let step_outcome = machine.step(GBA_PPU_HDRAW_CYCLE_COUNT).unwrap();

        assert_eq!(step_outcome.ppu_step_outcome().hblank_start_count(), 1);
        assert_eq!(step_outcome.hblank_dma_activation_count(), 1);
        assert_eq!(machine.pending_dma_channel(), Some(GbaDmaChannelId::Dma1));
    }

    #[test]
    fn vblank_entry_activates_vblank_dma_channels() {
        let mut machine = GbaMachine::new().unwrap();
        configure_dma_channel(&mut machine, GbaDmaChannelId::Dma0, 0x9000);

        let step_outcome = machine.step(GBA_PPU_SCANLINE_CYCLE_COUNT * 160).unwrap();

        assert_eq!(step_outcome.ppu_step_outcome().vblank_entry_count(), 1);
        assert_eq!(step_outcome.vblank_dma_activation_count(), 1);
        assert_eq!(machine.pending_dma_channel(), Some(GbaDmaChannelId::Dma0));
    }

    #[test]
    fn timer_overflows_are_recorded_in_machine_step_outcomes() {
        let mut machine = GbaMachine::new().unwrap();
        machine
            .timer_controller
            .write_reload(GbaTimerId::Timer0, 0xFFFF);
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                machine
                    .timer_controller
                    .write_control(register_bank, GbaTimerId::Timer0, 0x00C0)
            })
            .unwrap();

        let step_outcome = machine.step(1).unwrap();

        assert_eq!(
            step_outcome
                .timer_step_outcome()
                .overflow_count(GbaTimerId::Timer0),
            1
        );
        machine
            .memory_map
            .with_io_register_bank(|register_bank| {
                assert_eq!(register_bank.interrupt_request(), 0x0008);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn timer_overflows_drive_direct_sound_sampling_in_machine_step_outcomes() {
        let mut machine = GbaMachine::new().unwrap();
        machine
            .timer_controller
            .write_reload(GbaTimerId::Timer0, 0xFFFE);
        machine
            .memory_map
            .with_io_register_bank_mut(|register_bank| {
                machine
                    .audio_controller
                    .write_enable_control(register_bank, 0x0080)?;
                machine
                    .audio_controller
                    .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0403_0201)?;
                machine
                    .audio_controller
                    .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0807_0605)?;
                machine
                    .audio_controller
                    .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x0C0B_0A09)?;
                machine
                    .audio_controller
                    .write_fifo_word(register_bank, GbaAudioDirectSoundChannelId::ChannelA, 0x100F_0E0D)?;
                machine
                    .timer_controller
                    .write_control(register_bank, GbaTimerId::Timer0, 0x0080)
            })
            .unwrap();

        let step_outcome = machine.step(4).unwrap();
        let channel_a_summary = step_outcome
            .audio_step_outcome()
            .direct_sound_summary(GbaAudioDirectSoundChannelId::ChannelA);

        assert_eq!(
            step_outcome
                .timer_step_outcome()
                .overflow_count(GbaTimerId::Timer0),
            2
        );
        assert_eq!(channel_a_summary.sample_count(), 2);
        assert_eq!(channel_a_summary.last_output_sample(), 2);
        assert!(channel_a_summary.dma_refill_requested());
        assert!(step_outcome.audio_step_outcome().any_dma_refill_requested());
    }

    fn configure_dma_channel(
        machine: &mut GbaMachine,
        channel_id: GbaDmaChannelId,
        control_value: u16,
    ) {
        let dma_controller = &mut machine.dma_controller;
        let memory_map = &mut machine.memory_map;
        memory_map
            .with_io_register_bank_mut(|register_bank| {
                dma_controller.write_source_address(register_bank, channel_id, 0x0200_0000)?;
                dma_controller.write_destination_address(register_bank, channel_id, 0x0300_0000)?;
                dma_controller.write_transfer_unit_count(register_bank, channel_id, 1)?;
                dma_controller.write_control(register_bank, channel_id, control_value)
            })
            .unwrap();
    }
}
