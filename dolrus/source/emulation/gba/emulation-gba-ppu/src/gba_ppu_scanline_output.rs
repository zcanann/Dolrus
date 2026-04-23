use common_errors::DolrusError;
use emulation_gba_memory::GbaMemoryMap;

use crate::{
    GbaPpuAffineScanlineOutput, GbaPpuBitmapScanlineOutput, GbaPpuColor, GbaPpuMode0ScanlineOutput, GbaPpuMode1ScanlineOutput, GbaPpuScanlinePreparation,
    GbaPpuScanlineWorkspace,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GbaPpuScanlineOutput {
    Mode0(GbaPpuMode0ScanlineOutput),
    Mode1(GbaPpuMode1ScanlineOutput),
    Mode2(GbaPpuAffineScanlineOutput),
    Mode3(GbaPpuBitmapScanlineOutput),
    Mode4(GbaPpuBitmapScanlineOutput),
    Mode5(GbaPpuBitmapScanlineOutput),
}

impl GbaPpuScanlineOutput {
    pub const fn display_mode(&self) -> u8 {
        match self {
            Self::Mode0(_) => 0,
            Self::Mode1(_) => 1,
            Self::Mode2(_) => 2,
            Self::Mode3(_) => 3,
            Self::Mode4(_) => 4,
            Self::Mode5(_) => 5,
        }
    }

    pub fn write_colors_into(
        &self,
        destination: &mut [GbaPpuColor],
    ) {
        match self {
            Self::Mode0(scanline_output) => copy_scanline_colors(destination, scanline_output.colors()),
            Self::Mode1(scanline_output) => copy_scanline_colors(destination, scanline_output.colors()),
            Self::Mode2(scanline_output) => copy_scanline_colors(destination, scanline_output.colors()),
            Self::Mode3(scanline_output) | Self::Mode4(scanline_output) | Self::Mode5(scanline_output) => {
                copy_scanline_colors(destination, scanline_output.colors())
            }
        }
    }

    pub fn color(
        &self,
        pixel: u16,
    ) -> Option<GbaPpuColor> {
        match self {
            Self::Mode0(scanline_output) => scanline_output
                .pixel(pixel)
                .map(|scanline_pixel| scanline_pixel.color()),
            Self::Mode1(scanline_output) => scanline_output
                .pixel(pixel)
                .map(|scanline_pixel| scanline_pixel.color()),
            Self::Mode2(scanline_output) => scanline_output
                .pixel(pixel)
                .map(|scanline_pixel| scanline_pixel.color()),
            Self::Mode3(scanline_output) | Self::Mode4(scanline_output) | Self::Mode5(scanline_output) => scanline_output
                .pixel(pixel)
                .map(|scanline_pixel| scanline_pixel.color()),
        }
    }

    pub fn scanline(&self) -> u16 {
        match self {
            Self::Mode0(scanline_output) => scanline_output.scanline(),
            Self::Mode1(scanline_output) => scanline_output.scanline(),
            Self::Mode2(scanline_output) => scanline_output.scanline(),
            Self::Mode3(scanline_output) | Self::Mode4(scanline_output) | Self::Mode5(scanline_output) => scanline_output.scanline(),
        }
    }
}

fn copy_scanline_colors(
    destination: &mut [GbaPpuColor],
    colors: &[GbaPpuColor],
) {
    debug_assert_eq!(destination.len(), colors.len());
    destination.copy_from_slice(colors);
}

impl GbaPpuScanlinePreparation {
    pub fn resolve_scanline_output(
        self,
        memory_map: &GbaMemoryMap,
    ) -> Result<GbaPpuScanlineOutput, DolrusError> {
        let mut workspace = GbaPpuScanlineWorkspace::new();
        self.resolve_scanline_output_with_workspace(memory_map, &mut workspace)
    }

    pub(crate) fn resolve_scanline_output_with_workspace(
        self,
        memory_map: &GbaMemoryMap,
        workspace: &mut GbaPpuScanlineWorkspace,
    ) -> Result<GbaPpuScanlineOutput, DolrusError> {
        match self.display_control().display_mode() {
            0 => self
                .resolve_mode_0_scanline_output_with_workspace(memory_map, workspace)?
                .map(GbaPpuScanlineOutput::Mode0)
                .ok_or_else(|| missing_mode_output_error(0)),
            1 => self
                .resolve_mode_1_scanline_output(memory_map)?
                .map(GbaPpuScanlineOutput::Mode1)
                .ok_or_else(|| missing_mode_output_error(1)),
            2 => self
                .resolve_affine_scanline_output(memory_map)?
                .map(GbaPpuScanlineOutput::Mode2)
                .ok_or_else(|| missing_mode_output_error(2)),
            3 => self
                .resolve_bitmap_scanline_output(memory_map)?
                .map(GbaPpuScanlineOutput::Mode3)
                .ok_or_else(|| missing_mode_output_error(3)),
            4 => self
                .resolve_bitmap_scanline_output(memory_map)?
                .map(GbaPpuScanlineOutput::Mode4)
                .ok_or_else(|| missing_mode_output_error(4)),
            5 => self
                .resolve_bitmap_scanline_output(memory_map)?
                .map(GbaPpuScanlineOutput::Mode5)
                .ok_or_else(|| missing_mode_output_error(5)),
            display_mode => Err(DolrusError::new(format!(
                "gba ppu scanline output does not support display mode {display_mode}"
            ))),
        }
    }

    pub(crate) fn write_scanline_colors_with_workspace(
        self,
        memory_map: &GbaMemoryMap,
        expected_scanline: u16,
        workspace: &mut GbaPpuScanlineWorkspace,
        destination: &mut [GbaPpuColor],
    ) -> Result<(), DolrusError> {
        match self.display_control().display_mode() {
            0 => {
                let scanline_output = self
                    .resolve_mode_0_scanline_output_with_workspace(memory_map, workspace)?
                    .ok_or_else(|| missing_mode_output_error(0))?;
                write_resolved_scanline_colors(destination, expected_scanline, scanline_output.scanline(), scanline_output.colors())
            }
            1 => {
                let scanline_output = self
                    .resolve_mode_1_scanline_output(memory_map)?
                    .ok_or_else(|| missing_mode_output_error(1))?;
                write_resolved_scanline_colors(destination, expected_scanline, scanline_output.scanline(), scanline_output.colors())
            }
            2 => {
                let scanline_output = self
                    .resolve_affine_scanline_output(memory_map)?
                    .ok_or_else(|| missing_mode_output_error(2))?;
                write_resolved_scanline_colors(destination, expected_scanline, scanline_output.scanline(), scanline_output.colors())
            }
            3 => {
                let scanline_output = self
                    .resolve_bitmap_scanline_output(memory_map)?
                    .ok_or_else(|| missing_mode_output_error(3))?;
                write_resolved_scanline_colors(destination, expected_scanline, scanline_output.scanline(), scanline_output.colors())
            }
            4 => {
                let scanline_output = self
                    .resolve_bitmap_scanline_output(memory_map)?
                    .ok_or_else(|| missing_mode_output_error(4))?;
                write_resolved_scanline_colors(destination, expected_scanline, scanline_output.scanline(), scanline_output.colors())
            }
            5 => {
                let scanline_output = self
                    .resolve_bitmap_scanline_output(memory_map)?
                    .ok_or_else(|| missing_mode_output_error(5))?;
                write_resolved_scanline_colors(destination, expected_scanline, scanline_output.scanline(), scanline_output.colors())
            }
            display_mode => Err(DolrusError::new(format!(
                "gba ppu scanline output does not support display mode {display_mode}"
            ))),
        }
    }
}

fn write_resolved_scanline_colors(
    destination: &mut [GbaPpuColor],
    expected_scanline: u16,
    resolved_scanline: u16,
    colors: &[GbaPpuColor],
) -> Result<(), DolrusError> {
    if resolved_scanline != expected_scanline {
        return Err(DolrusError::new(format!(
            "gba ppu scanline color write expected scanline {expected_scanline} but resolved scanline {resolved_scanline}"
        )));
    }

    copy_scanline_colors(destination, colors);
    Ok(())
}

fn missing_mode_output_error(display_mode: u8) -> DolrusError {
    DolrusError::new(format!(
        "gba ppu scanline output unexpectedly resolved no scanline output for display mode {display_mode}"
    ))
}
