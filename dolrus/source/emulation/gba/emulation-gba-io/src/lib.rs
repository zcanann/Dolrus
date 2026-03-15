mod gba_affine_background;
mod gba_background_control;
mod gba_background_offset;
mod gba_display_control;
mod gba_io_register;
mod gba_io_register_bank;
mod gba_io_register_bank_access;
mod gba_io_register_bank_reset;
mod gba_io_register_bank_write_rules;

#[cfg(test)]
mod gba_io_register_bank_tests;

pub use gba_affine_background::{
    GbaAffineBackgroundId, GbaAffineBackgroundParameter, GbaAffineBackgroundParameterComponent, GbaAffineBackgroundReferenceAxis,
    GbaAffineBackgroundReferenceHalfword, GbaAffineBackgroundReferencePoint,
};
pub use gba_background_control::{GBA_BACKGROUND_COUNT, GbaBackgroundControl, GbaBackgroundId};
pub use gba_background_offset::{GbaBackgroundOffset, GbaBackgroundOffsetAxis};
pub use gba_display_control::GbaDisplayControl;
pub use gba_io_register::*;
pub use gba_io_register_bank::GbaIoRegisterBank;
