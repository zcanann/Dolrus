mod boot;
mod register_access;
mod register_write_dispatch;
mod scanline_queries;
mod timing;

use std::cell::RefCell;

use emulation_gba_io::{GbaAffineBackgroundId, GbaDisplayControl, GbaIoRegisterBank};

use crate::{GbaPpuScanlineWorkspace, gba_ppu_affine_background_state::GbaPpuAffineBackgroundState};

const GBA_PPU_HDRAW_CYCLE_COUNT: u32 = 1008;
const GBA_PPU_HBLANK_CYCLE_COUNT: u32 = 224;
const GBA_PPU_VISIBLE_SCANLINE_COUNT: u16 = 160;
const GBA_PPU_TOTAL_SCANLINE_COUNT: u16 = 228;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaPpuHorizontalPhase {
    HBlank,
    HDraw,
}

impl GbaPpuHorizontalPhase {
    const fn cycle_count(self) -> u32 {
        match self {
            Self::HBlank => GBA_PPU_HBLANK_CYCLE_COUNT,
            Self::HDraw => GBA_PPU_HDRAW_CYCLE_COUNT,
        }
    }

    const fn next(self) -> Self {
        match self {
            Self::HBlank => Self::HDraw,
            Self::HDraw => Self::HBlank,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaPpuController {
    remaining_phase_cycle_count: u32,
    phase: GbaPpuHorizontalPhase,
    affine_background_2_state: GbaPpuAffineBackgroundState,
    affine_background_3_state: GbaPpuAffineBackgroundState,
    scanline_workspace: RefCell<Box<GbaPpuScanlineWorkspace>>,
}

impl Default for GbaPpuController {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaPpuController {
    pub fn new() -> Self {
        Self {
            remaining_phase_cycle_count: GbaPpuHorizontalPhase::HDraw.cycle_count(),
            phase: GbaPpuHorizontalPhase::HDraw,
            affine_background_2_state: GbaPpuAffineBackgroundState::new(),
            affine_background_3_state: GbaPpuAffineBackgroundState::new(),
            scanline_workspace: RefCell::new(Box::new(GbaPpuScanlineWorkspace::new())),
        }
    }

    fn reload_affine_background_state(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
    ) {
        match background_id {
            GbaAffineBackgroundId::Background2 => self
                .affine_background_2_state
                .reload_from_register_bank(register_bank, background_id),
            GbaAffineBackgroundId::Background3 => self
                .affine_background_3_state
                .reload_from_register_bank(register_bank, background_id),
        }
    }
}

const fn background_supports_affine_scanline_state(
    display_control: GbaDisplayControl,
    background_id: GbaAffineBackgroundId,
) -> bool {
    match (display_control.display_mode(), background_id) {
        (1 | 2 | 3 | 4 | 5, GbaAffineBackgroundId::Background2) => true,
        (2, GbaAffineBackgroundId::Background3) => true,
        _ => false,
    }
}
