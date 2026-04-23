use emulation_gba_io::{GbaBlendAlphaCoefficients, GbaBlendEffect};

use crate::{GbaPpuObjectMode, GbaPpuObjectPixel, GbaPpuScanlineCompositingCandidate, GbaPpuScanlineCompositingSegment};

pub(crate) const fn alpha_effect_is_active(
    blend_effect: GbaBlendEffect,
    blend_alpha_coefficients: GbaBlendAlphaCoefficients,
) -> bool {
    matches!(blend_effect, GbaBlendEffect::Alpha)
        && !(blend_alpha_coefficients.target_1_coefficient() == 0x10 && blend_alpha_coefficients.target_2_coefficient() == 0)
}

pub(crate) const fn object_pixel_is_frontmost_over_candidate(
    object_pixel: GbaPpuObjectPixel,
    frontmost_candidate: GbaPpuScanlineCompositingCandidate,
) -> bool {
    object_priority_is_frontmost_over_candidate(object_pixel.priority(), frontmost_candidate)
}

pub(crate) const fn object_priority_is_frontmost_over_candidate(
    object_priority: u8,
    frontmost_candidate: GbaPpuScanlineCompositingCandidate,
) -> bool {
    match frontmost_candidate {
        GbaPpuScanlineCompositingCandidate::Background(background_layer) => {
            if object_priority != background_layer.priority() {
                object_priority < background_layer.priority()
            } else {
                true
            }
        }
        GbaPpuScanlineCompositingCandidate::Backdrop(_) => true,
    }
}

pub(crate) const fn object_pixel_can_alpha_blend(
    blend_effect: GbaBlendEffect,
    blend_alpha_coefficients: GbaBlendAlphaCoefficients,
    compositing_segment: GbaPpuScanlineCompositingSegment,
    object_pixel: GbaPpuObjectPixel,
) -> bool {
    object_mode_can_alpha_blend(blend_effect, blend_alpha_coefficients, compositing_segment, object_pixel.mode())
}

pub(crate) const fn object_mode_can_alpha_blend(
    blend_effect: GbaBlendEffect,
    blend_alpha_coefficients: GbaBlendAlphaCoefficients,
    compositing_segment: GbaPpuScanlineCompositingSegment,
    object_mode: GbaPpuObjectMode,
) -> bool {
    alpha_effect_is_active(blend_effect, blend_alpha_coefficients)
        && (compositing_segment.object_target_1_color_effect_enabled() || matches!(object_mode, GbaPpuObjectMode::SemiTransparent))
}
