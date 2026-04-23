use common_errors::DolrusError;
use emulation_gba_io::{GbaBlendAlphaCoefficients, GbaBlendControl};
use emulation_gba_memory::GbaMemoryMap;

use crate::{
    GbaPpuBackgroundLayer, GbaPpuObjectPixel, GbaPpuScanlineBackdropPlan, GbaPpuScanlineCompositingPlan, GbaPpuScanlineLayerPlan, GbaPpuScanlineObjectCache,
    GbaPpuScanlinePreparation, GbaPpuTextBackgroundPixel, GbaPpuTextBackgroundPixelCache,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaPpuMode0RenderContext {
    backdrop_plan: GbaPpuScanlineBackdropPlan,
    compositing_plan: GbaPpuScanlineCompositingPlan,
    layer_plan: GbaPpuScanlineLayerPlan,
    object_cache: GbaPpuScanlineObjectCache,
    scanline_preparation: GbaPpuScanlinePreparation,
}

impl GbaPpuMode0RenderContext {
    pub(crate) const fn scanline(self) -> u16 {
        self.scanline_preparation.scanline()
    }

    pub(crate) const fn scanline_preparation(self) -> GbaPpuScanlinePreparation {
        self.scanline_preparation
    }

    #[cfg(test)]
    pub(crate) const fn layer_plan(self) -> GbaPpuScanlineLayerPlan {
        self.layer_plan
    }

    pub(crate) fn layer_segments(&self) -> &[crate::GbaPpuScanlineLayerSegment] {
        self.layer_plan.segments()
    }

    #[cfg(test)]
    pub(crate) const fn compositing_plan(self) -> GbaPpuScanlineCompositingPlan {
        self.compositing_plan
    }

    pub(crate) fn compositing_segments(&self) -> &[crate::GbaPpuScanlineCompositingSegment] {
        self.compositing_plan.segments()
    }

    pub(crate) fn backdrop_segments(&self) -> &[crate::GbaPpuScanlineBackdropSegment] {
        self.backdrop_plan.segments()
    }

    pub(crate) fn object_cache(&self) -> &GbaPpuScanlineObjectCache {
        &self.object_cache
    }

    pub(crate) const fn visibility(self) -> crate::GbaPpuScanlineVisibility {
        self.layer_plan.visibility()
    }

    pub(crate) const fn blend_control(self) -> GbaBlendControl {
        self.scanline_preparation.blend_control()
    }

    pub(crate) const fn blend_alpha_coefficients(self) -> GbaBlendAlphaCoefficients {
        self.scanline_preparation.blend_alpha_coefficients()
    }

    pub(crate) fn resolve_text_background_pixel_with_cache(
        &self,
        memory_map: &GbaMemoryMap,
        background_layer: GbaPpuBackgroundLayer,
        pixel: u16,
        cache: &mut GbaPpuTextBackgroundPixelCache,
    ) -> Result<Option<GbaPpuTextBackgroundPixel>, DolrusError> {
        self.scanline_preparation
            .resolve_text_background_pixel_from_background_layer_with_cache(memory_map, background_layer, pixel, cache)
    }

    pub(crate) fn resolve_frontmost_object_pixel(
        &self,
        memory_map: &GbaMemoryMap,
        pixel: u16,
    ) -> Result<Option<GbaPpuObjectPixel>, DolrusError> {
        self.scanline_preparation
            .resolve_object_pixel_from_visibility_with_cache(memory_map, self.visibility(), self.object_cache(), pixel)
    }
}

impl GbaPpuScanlinePreparation {
    pub(crate) fn prepare_mode_0_render_context(
        self,
        memory_map: &GbaMemoryMap,
    ) -> Result<Option<GbaPpuMode0RenderContext>, DolrusError> {
        if self.display_control().display_mode() != 0 || self.display_control().forced_blank() {
            return Ok(None);
        }

        let layer_plan = self.resolve_layer_plan();
        let compositing_plan = layer_plan.resolve_compositing_plan();
        let backdrop_plan = compositing_plan.resolve_backdrop_plan(memory_map.read_palette_entry(0)?);
        let object_cache = self.resolve_object_cache_for_visibility(memory_map, layer_plan.visibility())?;

        Ok(Some(GbaPpuMode0RenderContext {
            backdrop_plan,
            compositing_plan,
            layer_plan,
            object_cache,
            scanline_preparation: self,
        }))
    }
}
