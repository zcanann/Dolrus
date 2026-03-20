mod non_rom_queue_extension_assertions;
mod non_rom_store_fallthrough_assertions;
mod same_bank_non_rom_fallthrough_assertions;
mod shared_non_rom_fallthrough_assertion_support;
mod thumb_prefetch_queue_state_assertions;

pub(in super::super) use non_rom_queue_extension_assertions::{
    assert_arm_non_rom_prefetch_queue_extension_behavior, assert_thumb_non_rom_prefetch_queue_extension_behavior,
};
pub(in super::super) use non_rom_store_fallthrough_assertions::{
    assert_arm_non_rom_store_fallthrough_prefetch_behavior, assert_thumb_non_rom_store_fallthrough_prefetch_behavior,
};
pub(in super::super) use same_bank_non_rom_fallthrough_assertions::{
    assert_arm_non_rom_fallthrough_prefetch_behavior, assert_thumb_non_rom_fallthrough_prefetch_behavior,
};
pub(in super::super) use thumb_prefetch_queue_state_assertions::{
    assert_thumb_prefetch_queue_capacity_behavior, assert_thumb_stale_prefetch_state_replacement_behavior,
};
