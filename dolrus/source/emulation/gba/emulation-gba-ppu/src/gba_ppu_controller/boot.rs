use super::{GbaPpuController, GbaPpuHorizontalPhase};

const GBA_PPU_SKIP_BIOS_HDRAW_REMAINING_CYCLES: u32 = 117;

impl GbaPpuController {
    /// Initializes the PPU timing state to mGBA's post-skip-BIOS scanline position.
    pub fn initialize_skip_bios_timing_state(&mut self) {
        self.phase = GbaPpuHorizontalPhase::HDraw;
        self.remaining_phase_cycle_count = GBA_PPU_SKIP_BIOS_HDRAW_REMAINING_CYCLES;
    }
}
