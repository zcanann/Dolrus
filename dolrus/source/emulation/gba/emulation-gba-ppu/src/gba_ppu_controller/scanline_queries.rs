use common_errors::DolrusError;
use common_types::ScratchVec;
use emulation_gba_io::GbaIoRegisterBank;
use emulation_gba_memory::GbaMemoryMap;

use super::GbaPpuController;
use crate::gba_ppu_bitmap_scanline_output::classify_direct_bitmap_scanline_path;
use crate::{
    GbaPpuAffineBackgroundPixel, GbaPpuAffineScanlineOutput, GbaPpuBitmapBackgroundPixel, GbaPpuBitmapColorRun, GbaPpuBitmapDirectScanlinePath,
    GbaPpuBitmapScanlineOutput, GbaPpuMode0ScanlineOutput, GbaPpuMode1ScanlineOutput, GbaPpuObjectPixel, GbaPpuScanlineOutput, GbaPpuScanlinePreparation,
    GbaPpuTextBackgroundPixel,
};

#[cfg(test)]
use crate::{
    GbaPpuScanlineBackdropPlan, GbaPpuScanlineColorEffectPlan, GbaPpuScanlineCompositingPlan, GbaPpuScanlineLayerPlan, GbaPpuScanlineVisibility,
    GbaPpuScanlineWindowLayout,
};

impl GbaPpuController {
    pub(crate) fn prepare_scanline(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlinePreparation, DolrusError> {
        Ok(GbaPpuScanlinePreparation::from_register_bank(
            register_bank,
            self.affine_background_2_state,
            self.affine_background_3_state,
        ))
    }

    #[cfg(test)]
    pub(crate) fn prepare_scanline_window_layout(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlineWindowLayout, DolrusError> {
        Ok(self.prepare_scanline(register_bank)?.resolve_window_layout())
    }

    #[cfg(test)]
    pub(crate) fn prepare_scanline_visibility(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlineVisibility, DolrusError> {
        Ok(self.prepare_scanline(register_bank)?.resolve_visibility())
    }

    #[cfg(test)]
    pub(crate) fn prepare_scanline_layer_plan(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlineLayerPlan, DolrusError> {
        Ok(self.prepare_scanline(register_bank)?.resolve_layer_plan())
    }

    #[cfg(test)]
    pub(crate) fn prepare_scanline_compositing_plan(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlineCompositingPlan, DolrusError> {
        Ok(self
            .prepare_scanline(register_bank)?
            .resolve_layer_plan()
            .resolve_compositing_plan())
    }

    #[cfg(test)]
    pub(crate) fn prepare_scanline_color_effect_plan(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlineColorEffectPlan, DolrusError> {
        Ok(self
            .prepare_scanline(register_bank)?
            .resolve_layer_plan()
            .resolve_compositing_plan()
            .resolve_color_effect_plan())
    }

    #[cfg(test)]
    pub(crate) fn prepare_scanline_backdrop_plan(
        &self,
        register_bank: &GbaIoRegisterBank,
        backdrop_palette_color_value: u16,
    ) -> Result<GbaPpuScanlineBackdropPlan, DolrusError> {
        Ok(self
            .prepare_scanline(register_bank)?
            .resolve_layer_plan()
            .resolve_compositing_plan()
            .resolve_backdrop_plan(backdrop_palette_color_value))
    }

    pub fn resolve_bitmap_background_pixel(
        &self,
        memory_map: &GbaMemoryMap,
        pixel: u16,
    ) -> Result<Option<GbaPpuBitmapBackgroundPixel>, DolrusError> {
        memory_map.with_io_register_bank(|register_bank| {
            self.prepare_scanline(register_bank)?
                .resolve_bitmap_background_pixel(memory_map, pixel)
        })
    }

    pub fn resolve_affine_background_pixel(
        &self,
        memory_map: &GbaMemoryMap,
        background_id: emulation_gba_io::GbaAffineBackgroundId,
        pixel: u16,
    ) -> Result<Option<GbaPpuAffineBackgroundPixel>, DolrusError> {
        memory_map.with_io_register_bank(|register_bank| {
            self.prepare_scanline(register_bank)?
                .resolve_affine_background_pixel(memory_map, background_id, pixel)
        })
    }

    pub fn resolve_text_background_pixel(
        &self,
        memory_map: &GbaMemoryMap,
        background_id: emulation_gba_io::GbaBackgroundId,
        pixel: u16,
    ) -> Result<Option<GbaPpuTextBackgroundPixel>, DolrusError> {
        memory_map.with_io_register_bank(|register_bank| {
            self.prepare_scanline(register_bank)?
                .resolve_text_background_pixel(memory_map, background_id, pixel)
        })
    }

    pub fn resolve_object_pixel(
        &self,
        memory_map: &GbaMemoryMap,
        pixel: u16,
    ) -> Result<Option<GbaPpuObjectPixel>, DolrusError> {
        memory_map.with_io_register_bank(|register_bank| {
            self.prepare_scanline(register_bank)?
                .resolve_object_pixel(memory_map, pixel)
        })
    }

    pub fn resolve_bitmap_scanline_output(
        &self,
        memory_map: &GbaMemoryMap,
    ) -> Result<Option<GbaPpuBitmapScanlineOutput>, DolrusError> {
        memory_map.with_io_register_bank(|register_bank| {
            self.prepare_scanline(register_bank)?
                .resolve_bitmap_scanline_output(memory_map)
        })
    }

    pub fn classify_bitmap_direct_scanline_path(
        &self,
        memory_map: &GbaMemoryMap,
    ) -> Result<GbaPpuBitmapDirectScanlinePath, DolrusError> {
        memory_map.with_io_register_bank(|register_bank| self.classify_bitmap_direct_scanline_path_from_register_bank(register_bank))
    }

    pub fn classify_bitmap_direct_scanline_path_from_register_bank(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuBitmapDirectScanlinePath, DolrusError> {
        Ok(classify_direct_bitmap_scanline_path(self.prepare_scanline(register_bank)?))
    }

    pub fn resolve_affine_scanline_output(
        &self,
        memory_map: &GbaMemoryMap,
    ) -> Result<Option<GbaPpuAffineScanlineOutput>, DolrusError> {
        memory_map.with_io_register_bank(|register_bank| {
            self.prepare_scanline(register_bank)?
                .resolve_affine_scanline_output(memory_map)
        })
    }

    pub fn resolve_mode_0_scanline_output(
        &self,
        memory_map: &GbaMemoryMap,
    ) -> Result<Option<GbaPpuMode0ScanlineOutput>, DolrusError> {
        memory_map.with_io_register_bank(|register_bank| {
            let mut scanline_workspace = self.scanline_workspace.borrow_mut();
            self.prepare_scanline(register_bank)?
                .resolve_mode_0_scanline_output_with_workspace(memory_map, scanline_workspace.as_mut())
        })
    }

    pub fn resolve_mode_1_scanline_output(
        &self,
        memory_map: &GbaMemoryMap,
    ) -> Result<Option<GbaPpuMode1ScanlineOutput>, DolrusError> {
        memory_map.with_io_register_bank(|register_bank| {
            self.prepare_scanline(register_bank)?
                .resolve_mode_1_scanline_output(memory_map)
        })
    }

    pub fn resolve_scanline_output(
        &self,
        memory_map: &GbaMemoryMap,
    ) -> Result<GbaPpuScanlineOutput, DolrusError> {
        memory_map.with_io_register_bank(|register_bank| self.resolve_scanline_output_from_register_bank(register_bank, memory_map))
    }

    pub fn resolve_scanline_output_from_register_bank(
        &self,
        register_bank: &GbaIoRegisterBank,
        memory_map: &GbaMemoryMap,
    ) -> Result<GbaPpuScanlineOutput, DolrusError> {
        let mut scanline_workspace = self.scanline_workspace.borrow_mut();
        self.prepare_scanline(register_bank)?
            .resolve_scanline_output_with_workspace(memory_map, scanline_workspace.as_mut())
    }

    pub fn write_scanline_colors_from_register_bank(
        &self,
        register_bank: &GbaIoRegisterBank,
        memory_map: &GbaMemoryMap,
        expected_scanline: u16,
        destination: &mut [crate::GbaPpuColor],
    ) -> Result<(), DolrusError> {
        let mut scanline_workspace = self.scanline_workspace.borrow_mut();
        self.prepare_scanline(register_bank)?
            .write_scanline_colors_with_workspace(memory_map, expected_scanline, scanline_workspace.as_mut(), destination)
    }

    pub fn write_bitmap_scanline_colors_and_runs_from_register_bank(
        &self,
        register_bank: &GbaIoRegisterBank,
        memory_map: &GbaMemoryMap,
        expected_scanline: u16,
        destination_colors: &mut [crate::GbaPpuColor],
        destination_runs: &mut ScratchVec<GbaPpuBitmapColorRun>,
    ) -> Result<(), DolrusError> {
        let mut scanline_workspace = self.scanline_workspace.borrow_mut();
        self.prepare_scanline(register_bank)?
            .write_bitmap_scanline_colors_and_runs(memory_map, expected_scanline, scanline_workspace.as_mut(), destination_colors, destination_runs)
    }
}
