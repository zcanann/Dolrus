#![feature(portable_simd)]

mod gba_ppu_affine_background_pixel;
mod gba_ppu_affine_background_state;
mod gba_ppu_affine_scanline_output;
mod gba_ppu_affine_source_coordinates;
mod gba_ppu_bitmap_background_pixel;
mod gba_ppu_bitmap_scanline_output;
mod gba_ppu_color;
mod gba_ppu_controller;
mod gba_ppu_display_status;
#[cfg(test)]
mod gba_ppu_mode_0_render_context;
mod gba_ppu_mode_0_scanline_output;
mod gba_ppu_mode_1_scanline_output;
mod gba_ppu_object_pixel;
mod gba_ppu_scanline_backdrop_plan;
mod gba_ppu_scanline_color_effect_plan;
mod gba_ppu_scanline_compositing_plan;
mod gba_ppu_scanline_layer_plan;
mod gba_ppu_scanline_object_compositing;
mod gba_ppu_scanline_output;
mod gba_ppu_scanline_preparation;
mod gba_ppu_scanline_visibility;
mod gba_ppu_scanline_window_layout;
mod gba_ppu_scanline_workspace;
mod gba_ppu_step_outcome;
mod gba_ppu_text_background_pixel;

#[cfg(test)]
mod gba_ppu_affine_background_pixel_tests;
#[cfg(test)]
mod gba_ppu_affine_scanline_output_tests;
#[cfg(test)]
mod gba_ppu_bitmap_background_pixel_tests;
#[cfg(test)]
mod gba_ppu_bitmap_scanline_output_tests;
#[cfg(test)]
mod gba_ppu_color_tests;
#[cfg(test)]
mod gba_ppu_controller_tests;
#[cfg(test)]
mod gba_ppu_mode_0_scanline_output_tests;
#[cfg(test)]
mod gba_ppu_mode_1_scanline_output_tests;
#[cfg(test)]
mod gba_ppu_object_pixel_tests;
#[cfg(test)]
mod gba_ppu_scanline_backdrop_plan_tests;
#[cfg(test)]
mod gba_ppu_scanline_color_effect_plan_tests;
#[cfg(test)]
mod gba_ppu_scanline_compositing_plan_tests;
#[cfg(test)]
mod gba_ppu_scanline_layer_plan_tests;
#[cfg(test)]
mod gba_ppu_scanline_output_tests;
#[cfg(test)]
mod gba_ppu_scanline_preparation_tests;
#[cfg(test)]
mod gba_ppu_scanline_visibility_tests;
#[cfg(test)]
mod gba_ppu_scanline_window_layout_tests;
#[cfg(test)]
mod gba_ppu_text_background_pixel_tests;

pub use gba_ppu_affine_background_pixel::GbaPpuAffineBackgroundPixel;
pub use gba_ppu_affine_scanline_output::{GbaPpuAffineScanlineOutput, GbaPpuAffineScanlineOutputBackgroundPixel, GbaPpuAffineScanlineOutputPixel};
pub use gba_ppu_bitmap_background_pixel::GbaPpuBitmapBackgroundPixel;
pub use gba_ppu_bitmap_scanline_output::{
    GbaPpuBitmapColorRun, GbaPpuBitmapDirectScanlineMissReason, GbaPpuBitmapDirectScanlinePath, GbaPpuBitmapScanlineOutput, GbaPpuBitmapScanlineOutputPixel,
};
pub use gba_ppu_color::GbaPpuColor;
pub use gba_ppu_controller::GbaPpuController;
pub use gba_ppu_display_status::GbaPpuDisplayStatus;
pub use gba_ppu_mode_0_scanline_output::{GbaPpuMode0ScanlineOutput, GbaPpuMode0ScanlineOutputBackgroundPixel, GbaPpuMode0ScanlineOutputPixel};
pub use gba_ppu_mode_1_scanline_output::{GbaPpuMode1ScanlineOutput, GbaPpuMode1ScanlineOutputBackgroundPixel, GbaPpuMode1ScanlineOutputPixel};
pub use gba_ppu_object_pixel::{GbaPpuObjectMode, GbaPpuObjectPixel};
pub(crate) use gba_ppu_object_pixel::{GbaPpuResolvedObjectTileRow, GbaPpuScanlineObjectCache, GbaPpuScanlineObjectRowCache};
pub(crate) use gba_ppu_scanline_backdrop_plan::{GbaPpuScanlineBackdropPlan, GbaPpuScanlineBackdropSegment};
pub(crate) use gba_ppu_scanline_color_effect_plan::{GbaPpuScanlineColorEffectPlan, GbaPpuScanlineColorEffectSegment};
pub(crate) use gba_ppu_scanline_compositing_plan::{GbaPpuScanlineCompositingCandidate, GbaPpuScanlineCompositingPlan, GbaPpuScanlineCompositingSegment};
pub(crate) use gba_ppu_scanline_layer_plan::{
    GbaPpuBackdropLayer, GbaPpuBackgroundLayer, GbaPpuBackgroundRenderKind, GbaPpuScanlineLayerPlan, GbaPpuScanlineLayerSegment,
};
pub(crate) use gba_ppu_scanline_object_compositing::{
    alpha_effect_is_active, object_pixel_can_alpha_blend, object_pixel_is_frontmost_over_candidate, object_priority_is_frontmost_over_candidate,
};
pub use gba_ppu_scanline_output::GbaPpuScanlineOutput;
pub(crate) use gba_ppu_scanline_preparation::{GbaPpuPreparedWindow, GbaPpuScanlinePreparation};
pub(crate) use gba_ppu_scanline_visibility::{GbaPpuScanlineVisibility, GbaPpuScanlineVisibilitySegment};
#[cfg(test)]
pub(crate) use gba_ppu_scanline_window_layout::GbaPpuScanlineWindowLayout;
pub(crate) use gba_ppu_scanline_window_layout::GbaPpuScanlineWindowSegment;
pub(crate) use gba_ppu_scanline_workspace::{GbaPpuMode0CompositionKind, GbaPpuScanlineWorkspace};
pub use gba_ppu_step_outcome::GbaPpuStepOutcome;
pub use gba_ppu_text_background_pixel::GbaPpuTextBackgroundPixel;
pub(crate) use gba_ppu_text_background_pixel::{GbaPpuResolvedTextTileRow, GbaPpuTextBackgroundPixelCache};
