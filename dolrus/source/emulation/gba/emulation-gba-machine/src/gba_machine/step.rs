use common_errors::DolrusError;
use emulation_gba_dma::{GbaDmaController, GbaDmaTransferTiming};
use emulation_gba_memory::GbaMemoryMap;

use super::GbaMachine;
use super::audio_dma_request::request_audio_dma_refills;
use crate::GbaMachineStepOutcome;

impl GbaMachine {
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
        let audio_dma_bindings = self.audio_dma_bindings;
        let audio_dma_activation_count =
            request_audio_dma_refills(&mut self.dma_controller, memory_map, audio_dma_bindings, step_outcome.audio_step_outcome())?;
        for _activation_index in 0..audio_dma_activation_count {
            step_outcome.record_special_dma_activation();
        }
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
