mod gba_affine_background;
mod gba_background_control;
mod gba_background_offset;
mod gba_color_effect;
mod gba_display_control;
mod gba_io_register;
mod gba_io_register_bank;
mod gba_io_register_bank_access;
mod gba_io_register_bank_register_ram_reset;
mod gba_io_register_bank_reset;
mod gba_io_register_bank_write_rules;
mod gba_mosaic_control;
mod gba_waitstate_control;
mod gba_window;

#[cfg(test)]
mod gba_io_register_bank_tests;

pub use gba_affine_background::{
    GbaAffineBackgroundId, GbaAffineBackgroundParameter, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis,
    GbaAffineBackgroundReferenceHalfword, GbaAffineBackgroundReferencePoint,
};
pub use gba_background_control::{GBA_BACKGROUND_COUNT, GbaBackgroundControl, GbaBackgroundId};
pub use gba_background_offset::{GbaBackgroundOffset, GbaBackgroundOffsetAxis};
pub use gba_color_effect::{GbaBlendAlphaCoefficients, GbaBlendControl, GbaBlendEffect, GbaBrightnessCoefficient, GbaColorEffectTarget};
pub use gba_display_control::GbaDisplayControl;
pub use gba_io_register::*;
pub use gba_io_register_bank::GbaIoRegisterBank;
pub use gba_mosaic_control::GbaMosaicControl;
pub use gba_waitstate_control::{GbaGamePakWaitstateSlot, GbaWaitstateControl};
pub use gba_window::{GbaWindowAxis, GbaWindowBounds, GbaWindowControl, GbaWindowControlRegion, GbaWindowId};
