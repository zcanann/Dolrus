use common_errors::DolrusError;
use emulation_gba_memory::GbaMemoryMap;

use crate::{
    GbaPpuAffineScanlineOutput, GbaPpuBitmapScanlineOutput, GbaPpuColor, GbaPpuMode0ScanlineOutput, GbaPpuMode1ScanlineOutput, GbaPpuScanlinePreparation,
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
            Self::Mode0(scanline_output) => {
                debug_assert_eq!(destination.len(), scanline_output.pixels().len());
                for (destination_color, pixel) in destination
                    .iter_mut()
                    .zip(scanline_output.pixels().iter().copied())
                {
                    *destination_color = pixel.color();
                }
            }
            Self::Mode1(scanline_output) => {
                debug_assert_eq!(destination.len(), scanline_output.pixels().len());
                for (destination_color, pixel) in destination
                    .iter_mut()
                    .zip(scanline_output.pixels().iter().copied())
                {
                    *destination_color = pixel.color();
                }
            }
            Self::Mode2(scanline_output) => {
                debug_assert_eq!(destination.len(), scanline_output.pixels().len());
                for (destination_color, pixel) in destination
                    .iter_mut()
                    .zip(scanline_output.pixels().iter().copied())
                {
                    *destination_color = pixel.color();
                }
            }
            Self::Mode3(scanline_output) | Self::Mode4(scanline_output) | Self::Mode5(scanline_output) => {
                debug_assert_eq!(destination.len(), scanline_output.pixels().len());
                for (destination_color, pixel) in destination
                    .iter_mut()
                    .zip(scanline_output.pixels().iter().copied())
                {
                    *destination_color = pixel.color();
                }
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

impl GbaPpuScanlinePreparation {
    pub fn resolve_scanline_output(
        self,
        memory_map: &GbaMemoryMap,
    ) -> Result<GbaPpuScanlineOutput, DolrusError> {
        match self.display_control().display_mode() {
            0 => self
                .resolve_mode_0_scanline_output(memory_map)?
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
}

fn missing_mode_output_error(display_mode: u8) -> DolrusError {
    DolrusError::new(format!(
        "gba ppu scanline output unexpectedly resolved no scanline output for display mode {display_mode}"
    ))
}
