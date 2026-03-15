use emulation_gba_io::{GbaAffineBackgroundId, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis};

use crate::GbaPpuScanlinePreparation;

pub(crate) fn resolve_affine_source_coordinates(
    scanline_preparation: GbaPpuScanlinePreparation,
    background_id: GbaAffineBackgroundId,
    mosaic_enabled: bool,
    pixel: u16,
) -> (i32, i32) {
    let affine_background = scanline_preparation.affine_background(background_id);
    let horizontal_anchor_pixel = if !mosaic_enabled {
        pixel
    } else {
        let background_horizontal_span = u16::from(
            scanline_preparation
                .mosaic_control()
                .background_horizontal_span(),
        );
        pixel - (pixel % background_horizontal_span)
    };
    let vertical_anchor_scanline_count = if !mosaic_enabled {
        0
    } else {
        let background_vertical_span = u16::from(scanline_preparation.mosaic_control().background_vertical_span());
        scanline_preparation.scanline() % background_vertical_span
    };

    let current_x_reference = affine_background
        .current_reference(GbaAffineBackgroundReferenceAxis::X)
        .sign_extended_value();
    let current_y_reference = affine_background
        .current_reference(GbaAffineBackgroundReferenceAxis::Y)
        .sign_extended_value();
    let pa = i32::from(
        affine_background
            .parameter(GbaAffineBackgroundParameterComponent::Pa)
            .signed_value(),
    );
    let pb = i32::from(
        affine_background
            .parameter(GbaAffineBackgroundParameterComponent::Pb)
            .signed_value(),
    );
    let pc = i32::from(
        affine_background
            .parameter(GbaAffineBackgroundParameterComponent::Pc)
            .signed_value(),
    );
    let pd = i32::from(
        affine_background
            .parameter(GbaAffineBackgroundParameterComponent::Pd)
            .signed_value(),
    );
    let horizontal_anchor_pixel = i32::from(horizontal_anchor_pixel);
    let vertical_anchor_scanline_count = i32::from(vertical_anchor_scanline_count);

    (
        current_x_reference + (horizontal_anchor_pixel * pa) - (vertical_anchor_scanline_count * pb),
        current_y_reference + (horizontal_anchor_pixel * pc) - (vertical_anchor_scanline_count * pd),
    )
}
