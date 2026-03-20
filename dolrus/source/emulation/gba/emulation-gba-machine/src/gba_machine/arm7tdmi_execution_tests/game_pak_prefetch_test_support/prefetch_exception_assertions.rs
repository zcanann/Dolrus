mod rom_boundary_exception_assertions;
mod same_bank_exception_assertions;
mod shared_exception_assertion_support;

pub(in super::super) use rom_boundary_exception_assertions::{
    assert_arm_rom0_to_rom1_exception_prefetch_behavior, assert_arm_rom1_to_rom2_exception_prefetch_behavior,
    assert_thumb_rom0_to_rom1_exception_prefetch_behavior, assert_thumb_rom1_to_rom2_exception_prefetch_behavior,
};
pub(in super::super) use same_bank_exception_assertions::{assert_arm_exception_prefetch_behavior, assert_thumb_exception_prefetch_behavior};
