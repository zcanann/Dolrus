use common_errors::DolrusError;
use emulation_gba_ppu::GbaPpuScanlineOutput;

use super::GbaMachine;

impl GbaMachine {
    pub fn resolve_scanline_output(&self) -> Result<GbaPpuScanlineOutput, DolrusError> {
        self.ppu_controller.resolve_scanline_output(&self.memory_map)
    }
}
