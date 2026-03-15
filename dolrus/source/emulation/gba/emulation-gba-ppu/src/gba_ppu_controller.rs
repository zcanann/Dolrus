mod register_write_dispatch;

use common_errors::DolrusError;
use emulation_gba_interrupts::{GbaInterruptKind, request_interrupt};
use emulation_gba_io::{
    GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_BLDCNT_OFFSET, GBA_IO_REGISTER_BLDY_OFFSET, GBA_IO_REGISTER_DISPCNT_OFFSET,
    GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_MOSAIC_OFFSET, GbaAffineBackgroundId, GbaAffineBackgroundParameter, GbaAffineBackgroundParameterComponent,
    GbaAffineBackgroundReferenceAxis, GbaAffineBackgroundReferenceHalfword, GbaAffineBackgroundReferencePoint, GbaBackgroundControl, GbaBackgroundId,
    GbaBackgroundOffset, GbaBackgroundOffsetAxis, GbaBlendAlphaCoefficients, GbaBlendControl, GbaBrightnessCoefficient, GbaDisplayControl, GbaIoRegisterBank,
    GbaMosaicControl, GbaWindowAxis, GbaWindowBounds, GbaWindowControl, GbaWindowControlRegion, GbaWindowId,
};
use emulation_gba_memory::GbaMemoryMap;

use crate::gba_ppu_affine_background_state::GbaPpuAffineBackgroundState;
use crate::{
    GbaPpuBitmapBackgroundPixel, GbaPpuBitmapScanlineOutput, GbaPpuDisplayStatus, GbaPpuScanlineBackdropPlan, GbaPpuScanlineColorEffectPlan,
    GbaPpuScanlineCompositingPlan, GbaPpuScanlineLayerPlan, GbaPpuScanlinePreparation, GbaPpuScanlineVisibility, GbaPpuScanlineWindowLayout, GbaPpuStepOutcome,
};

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
}

impl Default for GbaPpuController {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaPpuController {
    pub fn read_background_control(
        &self,
        register_bank: &GbaIoRegisterBank,
        background_id: GbaBackgroundId,
    ) -> Result<GbaBackgroundControl, DolrusError> {
        Ok(register_bank.background_control_register(background_id))
    }

    pub fn read_background_offset(
        &self,
        register_bank: &GbaIoRegisterBank,
        background_id: GbaBackgroundId,
        axis: GbaBackgroundOffsetAxis,
    ) -> Result<GbaBackgroundOffset, DolrusError> {
        Ok(register_bank.background_offset_register(background_id, axis))
    }

    pub fn read_affine_background_parameter(
        &self,
        register_bank: &GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
        component: GbaAffineBackgroundParameterComponent,
    ) -> Result<GbaAffineBackgroundParameter, DolrusError> {
        Ok(register_bank.affine_background_parameter_register(background_id, component))
    }

    pub fn read_affine_background_reference(
        &self,
        register_bank: &GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
        axis: GbaAffineBackgroundReferenceAxis,
    ) -> Result<GbaAffineBackgroundReferencePoint, DolrusError> {
        Ok(register_bank.affine_background_reference_register(background_id, axis))
    }

    pub fn read_window_bounds(
        &self,
        register_bank: &GbaIoRegisterBank,
        window_id: GbaWindowId,
        axis: GbaWindowAxis,
    ) -> Result<GbaWindowBounds, DolrusError> {
        Ok(register_bank.window_bounds_register(window_id, axis))
    }

    pub fn read_window_control(
        &self,
        register_bank: &GbaIoRegisterBank,
        region: GbaWindowControlRegion,
    ) -> Result<GbaWindowControl, DolrusError> {
        Ok(register_bank.window_control_register(region))
    }

    pub fn read_mosaic_control(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaMosaicControl, DolrusError> {
        Ok(register_bank.mosaic_control_register())
    }

    pub fn read_blend_control(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaBlendControl, DolrusError> {
        Ok(register_bank.blend_control_register())
    }

    pub fn read_blend_alpha_coefficients(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaBlendAlphaCoefficients, DolrusError> {
        Ok(register_bank.blend_alpha_coefficients_register())
    }

    pub fn read_brightness_coefficient(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaBrightnessCoefficient, DolrusError> {
        Ok(register_bank.brightness_coefficient_register())
    }

    pub fn read_display_control(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaDisplayControl, DolrusError> {
        Ok(register_bank.display_control_register())
    }

    pub fn prepare_scanline(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlinePreparation, DolrusError> {
        Ok(GbaPpuScanlinePreparation::from_register_bank(
            register_bank,
            self.affine_background_2_state,
            self.affine_background_3_state,
        ))
    }

    pub fn prepare_scanline_window_layout(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlineWindowLayout, DolrusError> {
        Ok(self.prepare_scanline(register_bank)?.resolve_window_layout())
    }

    pub fn prepare_scanline_visibility(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlineVisibility, DolrusError> {
        Ok(self.prepare_scanline(register_bank)?.resolve_visibility())
    }

    pub fn prepare_scanline_layer_plan(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlineLayerPlan, DolrusError> {
        Ok(self.prepare_scanline(register_bank)?.resolve_layer_plan())
    }

    pub fn prepare_scanline_compositing_plan(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlineCompositingPlan, DolrusError> {
        Ok(self.prepare_scanline(register_bank)?.resolve_compositing_plan())
    }

    pub fn prepare_scanline_color_effect_plan(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuScanlineColorEffectPlan, DolrusError> {
        Ok(self
            .prepare_scanline(register_bank)?
            .resolve_color_effect_plan())
    }

    pub fn prepare_scanline_backdrop_plan(
        &self,
        register_bank: &GbaIoRegisterBank,
        backdrop_palette_color_value: u16,
    ) -> Result<GbaPpuScanlineBackdropPlan, DolrusError> {
        Ok(self
            .prepare_scanline(register_bank)?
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

    pub fn resolve_bitmap_scanline_output(
        &self,
        memory_map: &GbaMemoryMap,
    ) -> Result<Option<GbaPpuBitmapScanlineOutput>, DolrusError> {
        memory_map.with_io_register_bank(|register_bank| {
            self.prepare_scanline(register_bank)?
                .resolve_bitmap_scanline_output(memory_map)
        })
    }

    pub fn new() -> Self {
        Self {
            remaining_phase_cycle_count: GbaPpuHorizontalPhase::HDraw.cycle_count(),
            phase: GbaPpuHorizontalPhase::HDraw,
            affine_background_2_state: GbaPpuAffineBackgroundState::new(),
            affine_background_3_state: GbaPpuAffineBackgroundState::new(),
        }
    }

    pub fn read_display_status(
        &self,
        register_bank: &GbaIoRegisterBank,
    ) -> Result<GbaPpuDisplayStatus, DolrusError> {
        let raw_display_status = register_bank.read_halfword(u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET))?;
        Ok(GbaPpuDisplayStatus::new(raw_display_status))
    }

    pub fn step(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        mut elapsed_cycles: u32,
    ) -> Result<GbaPpuStepOutcome, DolrusError> {
        let mut step_outcome = GbaPpuStepOutcome::default();

        while elapsed_cycles != 0 {
            let consumed_cycle_count = elapsed_cycles.min(self.remaining_phase_cycle_count);
            self.remaining_phase_cycle_count -= consumed_cycle_count;
            elapsed_cycles -= consumed_cycle_count;

            if self.remaining_phase_cycle_count != 0 {
                continue;
            }

            match self.phase {
                GbaPpuHorizontalPhase::HBlank => self.enter_hdraw(register_bank, &mut step_outcome)?,
                GbaPpuHorizontalPhase::HDraw => self.enter_hblank(register_bank, &mut step_outcome)?,
            }

            self.phase = self.phase.next();
            self.remaining_phase_cycle_count = self.phase.cycle_count();
        }

        Ok(step_outcome)
    }

    pub fn write_display_control(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        display_control_value: u16,
    ) -> Result<GbaDisplayControl, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), display_control_value)?;
        self.read_display_control(register_bank)
    }

    pub fn write_background_control(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        background_id: GbaBackgroundId,
        background_control_value: u16,
    ) -> Result<GbaBackgroundControl, DolrusError> {
        register_bank.write_halfword(u32::from(background_id.control_register_offset()), background_control_value)?;
        self.read_background_control(register_bank, background_id)
    }

    pub fn write_background_offset(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        background_id: GbaBackgroundId,
        axis: GbaBackgroundOffsetAxis,
        background_offset_value: u16,
    ) -> Result<GbaBackgroundOffset, DolrusError> {
        register_bank.write_halfword(u32::from(background_id.offset_register_offset(axis)), background_offset_value)?;
        self.read_background_offset(register_bank, background_id, axis)
    }

    pub fn write_affine_background_parameter(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
        component: GbaAffineBackgroundParameterComponent,
        affine_parameter_value: u16,
    ) -> Result<GbaAffineBackgroundParameter, DolrusError> {
        register_bank.write_halfword(u32::from(background_id.parameter_register_offset(component)), affine_parameter_value)?;
        self.read_affine_background_parameter(register_bank, background_id, component)
    }

    pub fn write_affine_background_reference_halfword(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        background_id: GbaAffineBackgroundId,
        axis: GbaAffineBackgroundReferenceAxis,
        halfword: GbaAffineBackgroundReferenceHalfword,
        affine_reference_halfword_value: u16,
    ) -> Result<GbaAffineBackgroundReferencePoint, DolrusError> {
        register_bank.write_halfword(
            u32::from(background_id.reference_register_offset(axis, halfword)),
            affine_reference_halfword_value,
        )?;
        self.reload_affine_background_state(register_bank, background_id);
        self.read_affine_background_reference(register_bank, background_id, axis)
    }

    pub fn write_window_bounds(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        window_id: GbaWindowId,
        axis: GbaWindowAxis,
        bounds_value: u16,
    ) -> Result<GbaWindowBounds, DolrusError> {
        register_bank.write_halfword(u32::from(window_id.bounds_register_offset(axis)), bounds_value)?;
        self.read_window_bounds(register_bank, window_id, axis)
    }

    pub fn write_window_control_register(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        window_control_value: u16,
    ) -> Result<u16, DolrusError> {
        register_bank.write_halfword(u32::from(register_offset), window_control_value)?;
        register_bank.read_halfword(u32::from(register_offset))
    }

    pub fn write_mosaic_control(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        mosaic_value: u16,
    ) -> Result<GbaMosaicControl, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_MOSAIC_OFFSET), mosaic_value)?;
        self.read_mosaic_control(register_bank)
    }

    pub fn write_blend_control(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        blend_control_value: u16,
    ) -> Result<GbaBlendControl, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_BLDCNT_OFFSET), blend_control_value)?;
        self.read_blend_control(register_bank)
    }

    pub fn write_blend_alpha_coefficients(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        blend_alpha_value: u16,
    ) -> Result<GbaBlendAlphaCoefficients, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_BLDALPHA_OFFSET), blend_alpha_value)?;
        self.read_blend_alpha_coefficients(register_bank)
    }

    pub fn write_brightness_coefficient(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        brightness_value: u16,
    ) -> Result<GbaBrightnessCoefficient, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_BLDY_OFFSET), brightness_value)?;
        self.read_brightness_coefficient(register_bank)
    }

    pub fn write_display_status(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        display_status_value: u16,
    ) -> Result<GbaPpuDisplayStatus, DolrusError> {
        register_bank.write_halfword(u32::from(GBA_IO_REGISTER_DISPSTAT_OFFSET), display_status_value)?;

        let written_display_status = self.read_display_status(register_bank)?;
        let display_status = self.apply_current_vcounter_match(register_bank, written_display_status);
        if display_status.vcounter_irq_enabled() && !written_display_status.vcounter_matched() && display_status.vcounter_matched() {
            request_interrupt(register_bank, GbaInterruptKind::VCounter);
        }

        register_bank.set_display_status_value(display_status.raw_value());
        Ok(display_status)
    }

    fn apply_current_vcounter_match(
        &self,
        register_bank: &GbaIoRegisterBank,
        display_status: GbaPpuDisplayStatus,
    ) -> GbaPpuDisplayStatus {
        display_status.with_vcounter_matched(register_bank.vertical_count() == display_status.vcount_setting())
    }

    fn enter_hblank(
        &self,
        register_bank: &mut GbaIoRegisterBank,
        step_outcome: &mut GbaPpuStepOutcome,
    ) -> Result<(), DolrusError> {
        let display_status = self.read_display_status(register_bank)?.with_in_hblank(true);
        register_bank.set_display_status_value(display_status.raw_value());
        step_outcome.record_hblank_start();

        if register_bank.vertical_count() < GBA_PPU_VISIBLE_SCANLINE_COUNT && display_status.hblank_irq_enabled() {
            request_interrupt(register_bank, GbaInterruptKind::HBlank);
        }

        Ok(())
    }

    fn enter_hdraw(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        step_outcome: &mut GbaPpuStepOutcome,
    ) -> Result<(), DolrusError> {
        let previous_vertical_count = register_bank.vertical_count();
        let next_vertical_count = (previous_vertical_count + 1) % GBA_PPU_TOTAL_SCANLINE_COUNT;
        register_bank.set_vertical_count_value(next_vertical_count);
        self.advance_affine_background_state_for_next_scanline(register_bank, previous_vertical_count, next_vertical_count);

        let mut display_status = self.read_display_status(register_bank)?.with_in_hblank(false);
        let vcounter_previously_matched = display_status.vcounter_matched();
        display_status = self.apply_current_vcounter_match(register_bank, display_status);

        if display_status.vcounter_matched() && !vcounter_previously_matched {
            step_outcome.record_vcounter_match();
            if display_status.vcounter_irq_enabled() {
                request_interrupt(register_bank, GbaInterruptKind::VCounter);
            }
        }

        if next_vertical_count == GBA_PPU_VISIBLE_SCANLINE_COUNT {
            display_status = display_status.with_in_vblank(true);
            step_outcome.record_vblank_entry();
            if display_status.vblank_irq_enabled() {
                request_interrupt(register_bank, GbaInterruptKind::VBlank);
            }
        } else if next_vertical_count == GBA_PPU_TOTAL_SCANLINE_COUNT - 1 {
            display_status = display_status.with_in_vblank(false);
            step_outcome.record_vblank_exit();
        } else if next_vertical_count == 0 {
            step_outcome.record_frame_start();
        }

        register_bank.set_display_status_value(display_status.raw_value());
        Ok(())
    }

    fn advance_affine_background_state_for_next_scanline(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        previous_vertical_count: u16,
        next_vertical_count: u16,
    ) {
        if next_vertical_count == 0 {
            self.reload_affine_background_state(register_bank, GbaAffineBackgroundId::Background2);
            self.reload_affine_background_state(register_bank, GbaAffineBackgroundId::Background3);
            return;
        }

        if previous_vertical_count >= GBA_PPU_VISIBLE_SCANLINE_COUNT {
            return;
        }

        let display_control = register_bank.display_control_register();
        if display_control.background_2_enabled() && background_supports_affine_scanline_state(display_control, GbaAffineBackgroundId::Background2) {
            self.affine_background_2_state
                .advance_to_next_scanline(register_bank, GbaAffineBackgroundId::Background2);
        }
        if display_control.background_3_enabled() && background_supports_affine_scanline_state(display_control, GbaAffineBackgroundId::Background3) {
            self.affine_background_3_state
                .advance_to_next_scanline(register_bank, GbaAffineBackgroundId::Background3);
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
