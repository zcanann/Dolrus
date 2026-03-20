use emulation_arm_core::ArmExecutionMode;
use emulation_gba_io::{GbaGamePakWaitstateSlot, GbaWaitstateControl};

use super::super::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use super::execution_test_support::{
    WaitcntTestGamePakRegion, build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region,
    build_arm_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region, build_arm_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    build_arm_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region, build_arm_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    build_arm_waitcnt_prefetch_write_test_machine_for_region, build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region,
    build_thumb_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region, build_thumb_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    build_thumb_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region, build_thumb_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    build_thumb_waitcnt_prefetch_write_test_machine_for_region, execute_instruction_cycle_counts, execute_machine_instructions, read_waitcnt,
};

const WAITCNT_DISABLE_VALUE: u16 = 0x0414;
const WAITCNT_PREFETCH_ENABLED_SLOW_VALUE: u16 = 0x4404;
const WAITCNT_PREFETCH_ENABLED_VALUE: u16 = 0x4414;
const WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE: u16 = 0x4494;
const WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE: u16 = 0x4014;
const NON_ROM_WORD_LOAD_OVERLAP_SOURCE_CYCLE_COUNT: u32 = 7;
const WAITCNT_WRITE_STORE_OVERLAP_SOURCE_CYCLE_COUNT: u32 = 1;

#[test]
fn arm_waitcnt_write_disabling_prefetch_discards_banked_future_rom_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_discards_banked_future_rom_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn arm_waitcnt_write_disabling_prefetch_prevents_immediate_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_prevents_immediate_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn arm_waitcnt_write_disabling_prefetch_discards_banked_future_rom1_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_discards_banked_future_rom1_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn arm_waitcnt_write_disabling_prefetch_discards_banked_future_rom2_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_discards_banked_future_rom2_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn arm_waitcnt_write_disabling_prefetch_prevents_immediate_rom1_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_prevents_immediate_rom1_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn arm_waitcnt_write_disabling_prefetch_prevents_immediate_rom2_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_prevents_immediate_rom2_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_banks_immediate_future_rom_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_banks_immediate_future_rom_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_branch_fetch_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_branch_fetch_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_banks_immediate_future_rom1_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_banks_immediate_future_rom1_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_banks_immediate_future_rom2_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_banks_immediate_future_rom2_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_rom1_branch_fetch_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_rom1_branch_fetch_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_rom2_branch_fetch_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_rom2_branch_fetch_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_disabling_prefetch_discards_banked_future_rom_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_arm_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_disabling_prefetch_discards_banked_future_rom_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_thumb_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_disabling_prefetch_prevents_immediate_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_arm_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_disabling_prefetch_prevents_immediate_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_thumb_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_disabling_prefetch_discards_banked_future_rom1_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_arm_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_disabling_prefetch_discards_banked_future_rom1_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_thumb_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_disabling_prefetch_discards_banked_future_rom2_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_arm_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_disabling_prefetch_discards_banked_future_rom2_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_thumb_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_disabling_prefetch_prevents_immediate_rom1_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_arm_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_disabling_prefetch_prevents_immediate_rom1_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_thumb_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_disabling_prefetch_prevents_immediate_rom2_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_arm_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_disabling_prefetch_prevents_immediate_rom2_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_thumb_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_enabling_prefetch_banks_immediate_future_rom_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_arm_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_enabling_prefetch_banks_immediate_future_rom_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_thumb_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_enabling_prefetch_accelerates_only_the_immediate_branch_fetch_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_arm_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_enabling_prefetch_accelerates_only_the_immediate_branch_fetch_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_thumb_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_enabling_prefetch_banks_immediate_future_rom1_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_arm_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_enabling_prefetch_banks_immediate_future_rom1_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_thumb_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_enabling_prefetch_banks_immediate_future_rom2_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_arm_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_enabling_prefetch_banks_immediate_future_rom2_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_thumb_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_enabling_prefetch_accelerates_only_the_immediate_rom1_branch_fetch_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_arm_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_enabling_prefetch_accelerates_only_the_immediate_rom1_branch_fetch_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_thumb_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_enabling_prefetch_accelerates_only_the_immediate_rom2_branch_fetch_before_control_transfer_refill() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_arm_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_enabling_prefetch_accelerates_only_the_immediate_rom2_branch_fetch_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_thumb_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_to_a_slower_prefetch_enabled_waitstate2_preserves_already_banked_rom2_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_arm_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_to_a_slower_prefetch_enabled_waitstate2_preserves_already_banked_rom2_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_thumb_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_to_a_slower_prefetch_enabled_waitstate2_slows_immediate_rom2_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_arm_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_to_a_slower_prefetch_enabled_waitstate2_slows_immediate_rom2_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_thumb_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_to_a_faster_prefetch_enabled_waitstate2_preserves_already_banked_rom2_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_arm_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_to_a_faster_prefetch_enabled_waitstate2_preserves_already_banked_rom2_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_thumb_waitcnt_prefetch_high_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_high_byte_write_to_a_faster_prefetch_enabled_waitstate2_speeds_immediate_rom2_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_arm_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_high_byte_write_to_a_faster_prefetch_enabled_waitstate2_speeds_immediate_rom2_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
        build_thumb_waitcnt_prefetch_high_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_low_byte_write_to_a_slower_prefetch_enabled_waitstate_preserves_already_banked_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_arm_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_low_byte_write_to_a_slower_prefetch_enabled_waitstate_preserves_already_banked_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_thumb_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_low_byte_write_to_a_slower_prefetch_enabled_waitstate_slows_immediate_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_arm_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_low_byte_write_to_a_slower_prefetch_enabled_waitstate_slows_immediate_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_thumb_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_low_byte_write_to_a_slower_prefetch_enabled_waitstate1_preserves_already_banked_rom1_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_arm_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_low_byte_write_to_a_slower_prefetch_enabled_waitstate1_preserves_already_banked_rom1_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_thumb_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_low_byte_write_to_a_slower_prefetch_enabled_waitstate1_slows_immediate_rom1_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_arm_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_low_byte_write_to_a_slower_prefetch_enabled_waitstate1_slows_immediate_rom1_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_thumb_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate_preserves_already_banked_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate_preserves_already_banked_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate_slows_immediate_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate_slows_immediate_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate1_preserves_already_banked_rom1_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate1_slows_immediate_rom1_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate1_preserves_already_banked_rom1_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate1_slows_immediate_rom1_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate2_preserves_already_banked_rom2_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate2_slows_immediate_rom2_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate2_preserves_already_banked_rom2_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate2_slows_immediate_rom2_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn arm_waitcnt_write_to_a_faster_prefetch_enabled_waitstate_preserves_already_banked_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_faster_prefetch_enabled_waitstate_preserves_already_banked_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn arm_waitcnt_write_to_a_faster_prefetch_enabled_waitstate_speeds_immediate_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_faster_prefetch_enabled_waitstate_speeds_immediate_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn arm_waitcnt_low_byte_write_to_a_faster_prefetch_enabled_waitstate_preserves_already_banked_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_arm_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_low_byte_write_to_a_faster_prefetch_enabled_waitstate_preserves_already_banked_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_thumb_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_low_byte_write_to_a_faster_prefetch_enabled_waitstate_speeds_immediate_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_arm_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_low_byte_write_to_a_faster_prefetch_enabled_waitstate_speeds_immediate_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom0,
        build_thumb_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_write_to_a_faster_prefetch_enabled_waitstate1_preserves_already_banked_rom1_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_faster_prefetch_enabled_waitstate1_preserves_already_banked_rom1_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn arm_waitcnt_write_to_a_faster_prefetch_enabled_waitstate1_speeds_immediate_rom1_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_faster_prefetch_enabled_waitstate1_speeds_immediate_rom1_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn arm_waitcnt_low_byte_write_to_a_faster_prefetch_enabled_waitstate1_preserves_already_banked_rom1_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_arm_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_low_byte_write_to_a_faster_prefetch_enabled_waitstate1_preserves_already_banked_rom1_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_thumb_waitcnt_prefetch_low_byte_write_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_low_byte_write_to_a_faster_prefetch_enabled_waitstate1_speeds_immediate_rom1_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_arm_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn thumb_waitcnt_low_byte_write_to_a_faster_prefetch_enabled_waitstate1_speeds_immediate_rom1_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WaitcntTestGamePakRegion::Rom1,
        build_thumb_waitcnt_prefetch_low_byte_control_transfer_test_machine_for_region,
    );
}

#[test]
fn arm_waitcnt_write_to_a_faster_prefetch_enabled_waitstate2_preserves_already_banked_rom2_straight_line_fetch_credit() {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_faster_prefetch_enabled_waitstate2_preserves_already_banked_rom2_straight_line_fetch_credit() {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn arm_waitcnt_write_to_a_faster_prefetch_enabled_waitstate2_speeds_immediate_rom2_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_faster_prefetch_enabled_waitstate2_speeds_immediate_rom2_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

fn assert_arm_waitcnt_write_updates_straight_line_fetches_in_region(
    initial_waitcnt: u16,
    rewritten_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) {
    assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        initial_waitcnt,
        rewritten_waitcnt,
        region,
        build_arm_waitcnt_prefetch_write_test_machine_for_region,
    );
}

fn assert_arm_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
    initial_waitcnt: u16,
    rewritten_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
    build_machine: fn(u16, u16, WaitcntTestGamePakRegion) -> super::super::GbaMachine,
) {
    let rewritten_cycle_counts = execute_instruction_cycle_counts::<8>(build_machine(initial_waitcnt, rewritten_waitcnt, region));
    let baseline_cycle_counts = execute_instruction_cycle_counts::<8>(build_machine(initial_waitcnt, initial_waitcnt, region));
    let machine = execute_machine_instructions(build_machine(initial_waitcnt, rewritten_waitcnt, region), 2);

    assert_eq!(rewritten_cycle_counts[0], baseline_cycle_counts[0]);
    assert_eq!(
        rewritten_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(initial_waitcnt, rewritten_waitcnt, region)
    );
    assert_eq!(
        baseline_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(initial_waitcnt, initial_waitcnt, region)
    );
    assert_eq!(
        rewritten_cycle_counts[2..],
        expected_arm_post_waitcnt_write_straight_line_fetch_cycle_counts(initial_waitcnt, rewritten_waitcnt, region)
    );
    assert_eq!(
        baseline_cycle_counts[2..],
        expected_arm_post_waitcnt_write_straight_line_fetch_cycle_counts(initial_waitcnt, initial_waitcnt, region)
    );
    assert_post_waitcnt_write_machine_state(&machine, initial_waitcnt, rewritten_waitcnt, region, ArmExecutionMode::Arm);
}

fn assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region(
    initial_waitcnt: u16,
    rewritten_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) {
    assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
        initial_waitcnt,
        rewritten_waitcnt,
        region,
        build_thumb_waitcnt_prefetch_write_test_machine_for_region,
    );
}

fn assert_thumb_waitcnt_write_updates_straight_line_fetches_in_region_with_builder(
    initial_waitcnt: u16,
    rewritten_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
    build_machine: fn(u16, u16, WaitcntTestGamePakRegion) -> super::super::GbaMachine,
) {
    let rewritten_cycle_counts = execute_instruction_cycle_counts::<8>(build_machine(initial_waitcnt, rewritten_waitcnt, region));
    let baseline_cycle_counts = execute_instruction_cycle_counts::<8>(build_machine(initial_waitcnt, initial_waitcnt, region));
    let machine = execute_machine_instructions(build_machine(initial_waitcnt, rewritten_waitcnt, region), 2);

    assert_eq!(rewritten_cycle_counts[0], baseline_cycle_counts[0]);
    assert_eq!(
        rewritten_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(initial_waitcnt, rewritten_waitcnt, region)
    );
    assert_eq!(
        baseline_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(initial_waitcnt, initial_waitcnt, region)
    );
    assert_eq!(
        rewritten_cycle_counts[2..],
        expected_thumb_post_waitcnt_write_straight_line_fetch_cycle_counts(initial_waitcnt, rewritten_waitcnt, region)
    );
    assert_eq!(
        baseline_cycle_counts[2..],
        expected_thumb_post_waitcnt_write_straight_line_fetch_cycle_counts(initial_waitcnt, initial_waitcnt, region)
    );
    assert_post_waitcnt_write_machine_state(&machine, initial_waitcnt, rewritten_waitcnt, region, ArmExecutionMode::Thumb);
}

fn assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region(
    initial_waitcnt: u16,
    rewritten_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) {
    assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        initial_waitcnt,
        rewritten_waitcnt,
        region,
        build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region,
    );
}

fn assert_arm_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
    initial_waitcnt: u16,
    rewritten_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
    build_machine: fn(u16, u16, WaitcntTestGamePakRegion) -> super::super::GbaMachine,
) {
    let rewritten_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(initial_waitcnt, rewritten_waitcnt, region));
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(initial_waitcnt, initial_waitcnt, region));
    let machine = execute_machine_instructions(build_machine(initial_waitcnt, rewritten_waitcnt, region), 2);

    assert_eq!(rewritten_cycle_counts[0], baseline_cycle_counts[0]);
    assert_eq!(
        rewritten_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(initial_waitcnt, rewritten_waitcnt, region)
    );
    assert_eq!(
        baseline_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(initial_waitcnt, initial_waitcnt, region)
    );
    assert_eq!(
        rewritten_cycle_counts[2..],
        expected_arm_post_waitcnt_write_control_transfer_cycle_counts(initial_waitcnt, rewritten_waitcnt, region)
    );
    assert_eq!(
        baseline_cycle_counts[2..],
        expected_arm_post_waitcnt_write_control_transfer_cycle_counts(initial_waitcnt, initial_waitcnt, region)
    );
    assert_post_waitcnt_write_machine_state(&machine, initial_waitcnt, rewritten_waitcnt, region, ArmExecutionMode::Arm);
}

fn assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region(
    initial_waitcnt: u16,
    rewritten_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) {
    assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
        initial_waitcnt,
        rewritten_waitcnt,
        region,
        build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region,
    );
}

fn assert_thumb_waitcnt_write_updates_control_transfer_fetches_in_region_with_builder(
    initial_waitcnt: u16,
    rewritten_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
    build_machine: fn(u16, u16, WaitcntTestGamePakRegion) -> super::super::GbaMachine,
) {
    let rewritten_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(initial_waitcnt, rewritten_waitcnt, region));
    let baseline_cycle_counts = execute_instruction_cycle_counts::<4>(build_machine(initial_waitcnt, initial_waitcnt, region));
    let machine = execute_machine_instructions(build_machine(initial_waitcnt, rewritten_waitcnt, region), 2);

    assert_eq!(rewritten_cycle_counts[0], baseline_cycle_counts[0]);
    assert_eq!(
        rewritten_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(initial_waitcnt, rewritten_waitcnt, region)
    );
    assert_eq!(
        baseline_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(initial_waitcnt, initial_waitcnt, region)
    );
    assert_eq!(
        rewritten_cycle_counts[2..],
        expected_thumb_post_waitcnt_write_control_transfer_cycle_counts(initial_waitcnt, rewritten_waitcnt, region)
    );
    assert_eq!(
        baseline_cycle_counts[2..],
        expected_thumb_post_waitcnt_write_control_transfer_cycle_counts(initial_waitcnt, initial_waitcnt, region)
    );
    assert_post_waitcnt_write_machine_state(&machine, initial_waitcnt, rewritten_waitcnt, region, ArmExecutionMode::Thumb);
}

fn expected_arm_sequential_fetch_cycle_count(
    waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> u32 {
    1 + u32::from(GbaWaitstateControl::new(waitcnt).rom_word_cycles(game_pak_waitstate_slot_for_region(region), true))
}

fn expected_thumb_sequential_fetch_cycle_count(
    waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> u32 {
    1 + u32::from(GbaWaitstateControl::new(waitcnt).rom_halfword_cycles(game_pak_waitstate_slot_for_region(region), true))
}

fn expected_prefetched_halfword_stall_cycle_count(
    waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> u32 {
    1 + u32::from(GbaWaitstateControl::new(waitcnt).rom_halfword_cycles(game_pak_waitstate_slot_for_region(region), true))
}

fn expected_arm_single_prefetched_fetch_cycle_count(
    waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> u32 {
    expected_prefetched_halfword_stall_cycle_count(waitcnt, region)
}

fn expected_thumb_single_prefetched_fetch_cycle_count() -> u32 {
    1
}

fn expected_arm_waitcnt_write_instruction_cycle_count(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> u32 {
    expected_waitcnt_write_instruction_fetch_cycle_count(initial_waitcnt, region, true)
        + expected_waitcnt_write_store_overlap_cycle_count(written_waitcnt, region)
}

fn expected_thumb_waitcnt_write_instruction_cycle_count(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> u32 {
    expected_waitcnt_write_instruction_fetch_cycle_count(initial_waitcnt, region, false)
        + expected_waitcnt_write_store_overlap_cycle_count(written_waitcnt, region)
}

fn expected_waitcnt_write_instruction_fetch_cycle_count(
    initial_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
    arm_execution: bool,
) -> u32 {
    let instruction_fetch_halfword_count = if arm_execution { 2 } else { 1 };
    let consumed_prefetched_halfword_count =
        expected_waitcnt_write_instruction_consumed_prefetched_halfword_count(initial_waitcnt, region, instruction_fetch_halfword_count);

    if arm_execution {
        match consumed_prefetched_halfword_count {
            0 => expected_arm_sequential_fetch_cycle_count(initial_waitcnt, region),
            1 => expected_arm_single_prefetched_fetch_cycle_count(initial_waitcnt, region),
            _ => 1,
        }
    } else {
        match consumed_prefetched_halfword_count {
            0 => expected_thumb_sequential_fetch_cycle_count(initial_waitcnt, region),
            _ => expected_thumb_single_prefetched_fetch_cycle_count(),
        }
    }
}

fn expected_waitcnt_write_store_overlap_cycle_count(
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> u32 {
    if GbaWaitstateControl::new(written_waitcnt).game_pak_prefetch_enabled() {
        expected_prefetched_halfword_stall_cycle_count(written_waitcnt, region)
    } else {
        1
    }
}

fn expected_arm_post_waitcnt_write_straight_line_fetch_cycle_counts(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> [u32; 6] {
    let mut remaining_prefetched_halfword_count = expected_post_waitcnt_write_prefetched_halfword_count(initial_waitcnt, written_waitcnt, region, 2);
    let mut cycle_counts = [0; 6];
    for cycle_count in &mut cycle_counts {
        if remaining_prefetched_halfword_count >= 2 {
            *cycle_count = 1;
            remaining_prefetched_halfword_count -= 2;
        } else if remaining_prefetched_halfword_count == 1 {
            *cycle_count = expected_arm_single_prefetched_fetch_cycle_count(written_waitcnt, region);
            remaining_prefetched_halfword_count = 0;
        } else {
            *cycle_count = expected_arm_sequential_fetch_cycle_count(written_waitcnt, region);
        }
    }
    cycle_counts
}

fn expected_thumb_post_waitcnt_write_straight_line_fetch_cycle_counts(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> [u32; 6] {
    let mut remaining_prefetched_halfword_count = expected_post_waitcnt_write_prefetched_halfword_count(initial_waitcnt, written_waitcnt, region, 1);
    let mut cycle_counts = [0; 6];
    for cycle_count in &mut cycle_counts {
        if remaining_prefetched_halfword_count != 0 {
            *cycle_count = expected_thumb_single_prefetched_fetch_cycle_count();
            remaining_prefetched_halfword_count -= 1;
        } else {
            *cycle_count = expected_thumb_sequential_fetch_cycle_count(written_waitcnt, region);
        }
    }
    cycle_counts
}

fn expected_arm_post_waitcnt_write_control_transfer_cycle_counts(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> [u32; 2] {
    [
        expected_arm_post_waitcnt_write_straight_line_fetch_cycle_counts(initial_waitcnt, written_waitcnt, region)[0]
            + expected_arm_control_transfer_refill_cycle_count(written_waitcnt, region),
        expected_arm_sequential_fetch_cycle_count(written_waitcnt, region),
    ]
}

fn expected_thumb_post_waitcnt_write_control_transfer_cycle_counts(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> [u32; 2] {
    [
        expected_thumb_post_waitcnt_write_straight_line_fetch_cycle_counts(initial_waitcnt, written_waitcnt, region)[0]
            + expected_thumb_control_transfer_refill_cycle_count(written_waitcnt, region),
        expected_thumb_sequential_fetch_cycle_count(written_waitcnt, region),
    ]
}

fn expected_post_waitcnt_write_prefetched_halfword_count(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
    write_instruction_fetch_halfword_count: u8,
) -> u8 {
    let prefetched_halfword_count_after_first_data_load =
        expected_prefetched_halfword_count_from_overlap(NON_ROM_WORD_LOAD_OVERLAP_SOURCE_CYCLE_COUNT, initial_waitcnt, region, 0);
    let remaining_prefetched_halfword_count_after_write_fetch = prefetched_halfword_count_after_first_data_load.saturating_sub(
        expected_waitcnt_write_instruction_consumed_prefetched_halfword_count(initial_waitcnt, region, write_instruction_fetch_halfword_count),
    );

    expected_prefetched_halfword_count_from_overlap(
        WAITCNT_WRITE_STORE_OVERLAP_SOURCE_CYCLE_COUNT,
        written_waitcnt,
        region,
        remaining_prefetched_halfword_count_after_write_fetch,
    )
}

fn expected_waitcnt_write_instruction_consumed_prefetched_halfword_count(
    initial_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
    instruction_fetch_halfword_count: u8,
) -> u8 {
    expected_prefetched_halfword_count_from_overlap(NON_ROM_WORD_LOAD_OVERLAP_SOURCE_CYCLE_COUNT, initial_waitcnt, region, 0)
        .min(instruction_fetch_halfword_count)
}

fn expected_prefetched_halfword_count_from_overlap(
    overlap_source_cycle_count: u32,
    waitcnt: u16,
    region: WaitcntTestGamePakRegion,
    existing_prefetched_halfword_count: u8,
) -> u8 {
    if overlap_source_cycle_count == 0 || !GbaWaitstateControl::new(waitcnt).game_pak_prefetch_enabled() {
        return 0;
    }

    let remaining_prefetch_capacity_halfword_count = 8_u8.saturating_sub(existing_prefetched_halfword_count);
    if remaining_prefetch_capacity_halfword_count == 0 {
        return existing_prefetched_halfword_count;
    }

    let first_prefetched_halfword_cycle_count = expected_prefetched_halfword_stall_cycle_count(waitcnt, region);
    let sequential_halfword_waitstate_cycle_count =
        expected_prefetched_halfword_stall_cycle_count(waitcnt, region) - expected_thumb_single_prefetched_fetch_cycle_count();
    let mut additional_prefetched_halfword_count = 1;
    let mut required_overlap_cycle_count = first_prefetched_halfword_cycle_count;

    while required_overlap_cycle_count < overlap_source_cycle_count && additional_prefetched_halfword_count < remaining_prefetch_capacity_halfword_count {
        required_overlap_cycle_count += sequential_halfword_waitstate_cycle_count;
        additional_prefetched_halfword_count += 1;
    }

    existing_prefetched_halfword_count
        .saturating_add(additional_prefetched_halfword_count)
        .min(8)
}

fn assert_post_waitcnt_write_machine_state(
    machine: &super::super::GbaMachine,
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
    execution_mode: ArmExecutionMode,
) {
    assert_eq!(read_waitcnt(machine), written_waitcnt);
    assert_eq!(
        machine.arm7tdmi_game_pak_prefetch_state,
        expected_post_waitcnt_write_prefetch_state(initial_waitcnt, written_waitcnt, region, execution_mode,)
    );
}

fn expected_post_waitcnt_write_prefetch_state(
    initial_waitcnt: u16,
    written_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
    execution_mode: ArmExecutionMode,
) -> Option<GbaMachineArm7tdmiGamePakPrefetchState> {
    let write_instruction_fetch_halfword_count = match execution_mode {
        ArmExecutionMode::Arm => 2,
        ArmExecutionMode::Thumb => 1,
    };
    let prefetched_halfword_count =
        expected_post_waitcnt_write_prefetched_halfword_count(initial_waitcnt, written_waitcnt, region, write_instruction_fetch_halfword_count);

    if prefetched_halfword_count == 0 {
        return None;
    }

    Some(GbaMachineArm7tdmiGamePakPrefetchState::new_for_test(
        waitcnt_test_region_source_instruction_address(region).wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2)),
        prefetched_halfword_count,
    ))
}

fn waitcnt_test_region_source_instruction_address(region: WaitcntTestGamePakRegion) -> u32 {
    match region {
        WaitcntTestGamePakRegion::Rom0 => 0x0800_0000,
        WaitcntTestGamePakRegion::Rom1 => 0x0A00_0000,
        WaitcntTestGamePakRegion::Rom2 => 0x0C00_0000,
    }
}

fn expected_arm_control_transfer_refill_cycle_count(
    waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> u32 {
    2 + u32::from(GbaWaitstateControl::new(waitcnt).rom_word_cycles(game_pak_waitstate_slot_for_region(region), false))
        + u32::from(GbaWaitstateControl::new(waitcnt).rom_word_cycles(game_pak_waitstate_slot_for_region(region), true))
}

fn expected_thumb_control_transfer_refill_cycle_count(
    waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) -> u32 {
    2 + u32::from(GbaWaitstateControl::new(waitcnt).rom_halfword_cycles(game_pak_waitstate_slot_for_region(region), false))
        + u32::from(GbaWaitstateControl::new(waitcnt).rom_halfword_cycles(game_pak_waitstate_slot_for_region(region), true))
}

fn game_pak_waitstate_slot_for_region(region: WaitcntTestGamePakRegion) -> GbaGamePakWaitstateSlot {
    match region {
        WaitcntTestGamePakRegion::Rom0 => GbaGamePakWaitstateSlot::WaitState0,
        WaitcntTestGamePakRegion::Rom1 => GbaGamePakWaitstateSlot::WaitState1,
        WaitcntTestGamePakRegion::Rom2 => GbaGamePakWaitstateSlot::WaitState2,
    }
}
