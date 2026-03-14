use common_errors::DolrusError;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaController, GbaDmaTransferTiming};
use emulation_gba_memory::GbaMemoryMap;
use emulation_gba_ppu::GbaPpuController;

use crate::GbaMachineStepOutcome;

#[derive(Debug)]
pub struct GbaMachine {
    dma_controller: GbaDmaController,
    memory_map: GbaMemoryMap,
    ppu_controller: GbaPpuController,
}

impl GbaMachine {
    pub fn new() -> Result<Self, DolrusError> {
        Ok(Self {
            dma_controller: GbaDmaController::new(),
            memory_map: GbaMemoryMap::new()?,
            ppu_controller: GbaPpuController::new(),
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
        let ppu_controller = &mut self.ppu_controller;
        let memory_map = &mut self.memory_map;
        let ppu_step_outcome = memory_map.with_io_register_bank_mut(|register_bank| ppu_controller.step(register_bank, elapsed_cycles))?;

        let mut step_outcome = GbaMachineStepOutcome::new(ppu_step_outcome);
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
    use emulation_gba_dma::GbaDmaChannelId;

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
