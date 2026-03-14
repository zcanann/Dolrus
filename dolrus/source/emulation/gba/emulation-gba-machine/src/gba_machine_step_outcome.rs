use emulation_gba_ppu::GbaPpuStepOutcome;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineStepOutcome {
    hblank_dma_activation_count: u32,
    ppu_step_outcome: GbaPpuStepOutcome,
    vblank_dma_activation_count: u32,
}

impl GbaMachineStepOutcome {
    pub const fn new(ppu_step_outcome: GbaPpuStepOutcome) -> Self {
        Self {
            hblank_dma_activation_count: 0,
            ppu_step_outcome,
            vblank_dma_activation_count: 0,
        }
    }

    pub const fn hblank_dma_activation_count(self) -> u32 {
        self.hblank_dma_activation_count
    }

    pub const fn ppu_step_outcome(self) -> GbaPpuStepOutcome {
        self.ppu_step_outcome
    }

    pub const fn vblank_dma_activation_count(self) -> u32 {
        self.vblank_dma_activation_count
    }

    pub(crate) fn record_hblank_dma_activation(&mut self) {
        self.hblank_dma_activation_count += 1;
    }

    pub(crate) fn record_vblank_dma_activation(&mut self) {
        self.vblank_dma_activation_count += 1;
    }
}
