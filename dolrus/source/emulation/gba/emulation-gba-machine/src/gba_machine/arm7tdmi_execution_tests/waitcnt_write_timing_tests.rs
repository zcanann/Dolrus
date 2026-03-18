use emulation_gba_io::{GbaGamePakWaitstateSlot, GbaWaitstateControl};

use super::execution_test_support::{
    WaitcntTestGamePakRegion, build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region, build_arm_waitcnt_prefetch_write_test_machine,
    build_arm_waitcnt_prefetch_write_test_machine_for_region, build_thumb_waitcnt_prefetch_control_transfer_test_machine,
    build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region, build_thumb_waitcnt_prefetch_write_test_machine,
    build_thumb_waitcnt_prefetch_write_test_machine_for_region, execute_instruction_cycle_counts, execute_machine_instructions, read_waitcnt,
};

const WAITCNT_DISABLE_VALUE: u16 = 0x0414;
const WAITCNT_PREFETCH_ENABLED_SLOW_VALUE: u16 = 0x4404;
const WAITCNT_PREFETCH_ENABLED_VALUE: u16 = 0x4414;
const WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE: u16 = 0x4494;
const WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE: u16 = 0x4014;

#[test]
fn arm_waitcnt_write_disabling_prefetch_discards_banked_future_rom_fetch_credit() {
    let disable_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_DISABLE_VALUE));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_PREFETCH_ENABLED_VALUE));
    let machine = execute_machine_instructions(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_DISABLE_VALUE), 2);

    assert_eq!(disable_cycle_counts[0], 11);
    assert_eq!(enabled_cycle_counts[0], 11);
    assert_eq!(disable_cycle_counts[2], 4);
    assert_eq!(disable_cycle_counts[3], 4);
    assert_eq!(enabled_cycle_counts[2], 1);
    assert_eq!(enabled_cycle_counts[3], 1);
    assert_eq!(read_waitcnt(&machine), WAITCNT_DISABLE_VALUE);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_discards_banked_future_rom_fetch_credit() {
    let disable_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine(WAITCNT_DISABLE_VALUE));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine(WAITCNT_PREFETCH_ENABLED_VALUE));
    let machine = execute_machine_instructions(build_thumb_waitcnt_prefetch_write_test_machine(WAITCNT_DISABLE_VALUE), 2);

    assert_eq!(disable_cycle_counts[0], 9);
    assert_eq!(enabled_cycle_counts[0], 9);
    assert_eq!(disable_cycle_counts[2], 2);
    assert_eq!(disable_cycle_counts[3], 2);
    assert_eq!(enabled_cycle_counts[2], 1);
    assert_eq!(enabled_cycle_counts[3], 1);
    assert_eq!(read_waitcnt(&machine), WAITCNT_DISABLE_VALUE);
}

#[test]
fn arm_waitcnt_write_disabling_prefetch_prevents_immediate_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_arm_waitcnt_write_disabling_prefetch_prevents_immediate_control_transfer_fetch_acceleration_in_region(WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_prevents_immediate_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_disabling_prefetch_prevents_immediate_control_transfer_fetch_acceleration_in_region(WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn arm_waitcnt_write_disabling_prefetch_discards_banked_future_rom1_fetch_credit() {
    assert_arm_waitcnt_write_disabling_prefetch_discards_banked_rom_fetch_credit_in_region(WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_discards_banked_future_rom1_fetch_credit() {
    assert_thumb_waitcnt_write_disabling_prefetch_discards_banked_rom_fetch_credit_in_region(WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn arm_waitcnt_write_disabling_prefetch_discards_banked_future_rom2_fetch_credit() {
    assert_arm_waitcnt_write_disabling_prefetch_discards_banked_rom_fetch_credit_in_region(WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_discards_banked_future_rom2_fetch_credit() {
    assert_thumb_waitcnt_write_disabling_prefetch_discards_banked_rom_fetch_credit_in_region(WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn arm_waitcnt_write_disabling_prefetch_prevents_immediate_rom1_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_arm_waitcnt_write_disabling_prefetch_prevents_immediate_control_transfer_fetch_acceleration_in_region(WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_prevents_immediate_rom1_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_disabling_prefetch_prevents_immediate_control_transfer_fetch_acceleration_in_region(WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn arm_waitcnt_write_disabling_prefetch_prevents_immediate_rom2_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_arm_waitcnt_write_disabling_prefetch_prevents_immediate_control_transfer_fetch_acceleration_in_region(WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn thumb_waitcnt_write_disabling_prefetch_prevents_immediate_rom2_branch_fetch_acceleration_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_disabling_prefetch_prevents_immediate_control_transfer_fetch_acceleration_in_region(WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_banks_immediate_future_rom_fetch_credit() {
    assert_arm_waitcnt_write_enabling_prefetch_banks_immediate_rom_fetch_credit_in_region(WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_banks_immediate_future_rom_fetch_credit() {
    assert_thumb_waitcnt_write_enabling_prefetch_banks_immediate_rom_fetch_credit_in_region(WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_branch_fetch_before_control_transfer_refill() {
    assert_arm_waitcnt_write_enabling_prefetch_accelerates_only_immediate_control_transfer_fetch_in_region(WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_branch_fetch_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_enabling_prefetch_accelerates_only_immediate_control_transfer_fetch_in_region(WaitcntTestGamePakRegion::Rom0);
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_banks_immediate_future_rom1_fetch_credit() {
    assert_arm_waitcnt_write_enabling_prefetch_banks_immediate_rom_fetch_credit_in_region(WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_banks_immediate_future_rom1_fetch_credit() {
    assert_thumb_waitcnt_write_enabling_prefetch_banks_immediate_rom_fetch_credit_in_region(WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_banks_immediate_future_rom2_fetch_credit() {
    assert_arm_waitcnt_write_enabling_prefetch_banks_immediate_rom_fetch_credit_in_region(WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_banks_immediate_future_rom2_fetch_credit() {
    assert_thumb_waitcnt_write_enabling_prefetch_banks_immediate_rom_fetch_credit_in_region(WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_rom1_branch_fetch_before_control_transfer_refill() {
    assert_arm_waitcnt_write_enabling_prefetch_accelerates_only_immediate_control_transfer_fetch_in_region(WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_rom1_branch_fetch_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_enabling_prefetch_accelerates_only_immediate_control_transfer_fetch_in_region(WaitcntTestGamePakRegion::Rom1);
}

#[test]
fn arm_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_rom2_branch_fetch_before_control_transfer_refill() {
    assert_arm_waitcnt_write_enabling_prefetch_accelerates_only_immediate_control_transfer_fetch_in_region(WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn thumb_waitcnt_write_enabling_prefetch_accelerates_only_the_immediate_rom2_branch_fetch_before_control_transfer_refill() {
    assert_thumb_waitcnt_write_enabling_prefetch_accelerates_only_immediate_control_transfer_fetch_in_region(WaitcntTestGamePakRegion::Rom2);
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate_slows_later_rom_fetches() {
    let slow_cycle_counts = execute_instruction_cycle_counts::<8>(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_PREFETCH_ENABLED_SLOW_VALUE));
    let fast_cycle_counts = execute_instruction_cycle_counts::<8>(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_PREFETCH_ENABLED_VALUE));
    let machine = execute_machine_instructions(build_arm_waitcnt_prefetch_write_test_machine(WAITCNT_PREFETCH_ENABLED_SLOW_VALUE), 2);

    assert_eq!(slow_cycle_counts[0], 11);
    assert_eq!(fast_cycle_counts[0], 11);
    assert_eq!(
        slow_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(
            WAITCNT_PREFETCH_ENABLED_VALUE,
            WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
            WaitcntTestGamePakRegion::Rom0,
        )
    );
    assert_eq!(
        fast_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, WaitcntTestGamePakRegion::Rom0,)
    );
    assert!(slow_cycle_counts[4..].iter().sum::<u32>() > fast_cycle_counts[4..].iter().sum::<u32>());
    assert!(slow_cycle_counts[7] > fast_cycle_counts[7]);
    assert_eq!(read_waitcnt(&machine), WAITCNT_PREFETCH_ENABLED_SLOW_VALUE);
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate_slows_later_rom_fetches() {
    let slow_cycle_counts =
        execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine(WAITCNT_PREFETCH_ENABLED_SLOW_VALUE));
    let fast_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine(WAITCNT_PREFETCH_ENABLED_VALUE));
    let machine = execute_machine_instructions(
        build_thumb_waitcnt_prefetch_control_transfer_test_machine(WAITCNT_PREFETCH_ENABLED_SLOW_VALUE),
        2,
    );

    assert_eq!(slow_cycle_counts[0], 9);
    assert_eq!(fast_cycle_counts[0], 9);
    assert_eq!(
        slow_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(
            WAITCNT_PREFETCH_ENABLED_VALUE,
            WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
            WaitcntTestGamePakRegion::Rom0,
        )
    );
    assert_eq!(
        fast_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, WaitcntTestGamePakRegion::Rom0,)
    );
    assert!(slow_cycle_counts[2] > fast_cycle_counts[2]);
    assert_eq!(read_waitcnt(&machine), WAITCNT_PREFETCH_ENABLED_SLOW_VALUE);
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate_slows_immediate_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_slows_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate_slows_immediate_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_slows_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom0,
    );
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate1_slows_later_rom1_fetches() {
    assert_arm_waitcnt_write_slows_later_rom_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate1_slows_immediate_rom1_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_slows_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate1_slows_later_rom1_fetches() {
    assert_thumb_waitcnt_write_slows_later_rom_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate1_slows_immediate_rom1_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_slows_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_WAITSTATE1_FAST_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WaitcntTestGamePakRegion::Rom1,
    );
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate2_slows_later_rom2_fetches() {
    assert_arm_waitcnt_write_slows_later_rom_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn arm_waitcnt_write_to_a_slower_prefetch_enabled_waitstate2_slows_immediate_rom2_branch_refill_and_target_fetches() {
    assert_arm_waitcnt_write_slows_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate2_slows_later_rom2_fetches() {
    assert_thumb_waitcnt_write_slows_later_rom_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

#[test]
fn thumb_waitcnt_write_to_a_slower_prefetch_enabled_waitstate2_slows_immediate_rom2_branch_refill_and_target_fetches() {
    assert_thumb_waitcnt_write_slows_control_transfer_fetches_in_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_WAITSTATE2_SLOW_VALUE,
        WaitcntTestGamePakRegion::Rom2,
    );
}

fn assert_arm_waitcnt_write_slows_later_rom_fetches_in_region(
    fast_waitcnt: u16,
    slow_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) {
    let slow_cycle_counts = execute_instruction_cycle_counts::<8>(build_arm_waitcnt_prefetch_write_test_machine_for_region(fast_waitcnt, slow_waitcnt, region));
    let fast_cycle_counts = execute_instruction_cycle_counts::<8>(build_arm_waitcnt_prefetch_write_test_machine_for_region(fast_waitcnt, fast_waitcnt, region));
    let machine = execute_machine_instructions(build_arm_waitcnt_prefetch_write_test_machine_for_region(fast_waitcnt, slow_waitcnt, region), 2);

    assert_eq!(slow_cycle_counts[0], fast_cycle_counts[0]);
    assert_eq!(
        slow_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(fast_waitcnt, slow_waitcnt, region)
    );
    assert_eq!(
        fast_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(fast_waitcnt, fast_waitcnt, region)
    );
    assert!(slow_cycle_counts[4..].iter().sum::<u32>() > fast_cycle_counts[4..].iter().sum::<u32>());
    assert!(slow_cycle_counts[7] > fast_cycle_counts[7]);
    assert_eq!(read_waitcnt(&machine), slow_waitcnt);
}

fn assert_thumb_waitcnt_write_slows_later_rom_fetches_in_region(
    fast_waitcnt: u16,
    slow_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) {
    let slow_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(
        fast_waitcnt,
        slow_waitcnt,
        region,
    ));
    let fast_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(
        fast_waitcnt,
        fast_waitcnt,
        region,
    ));
    let machine = execute_machine_instructions(
        build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(fast_waitcnt, slow_waitcnt, region),
        2,
    );

    assert_eq!(slow_cycle_counts[0], fast_cycle_counts[0]);
    assert_eq!(
        slow_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(fast_waitcnt, slow_waitcnt, region)
    );
    assert_eq!(
        fast_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(fast_waitcnt, fast_waitcnt, region)
    );
    assert!(slow_cycle_counts[2..].iter().sum::<u32>() > fast_cycle_counts[2..].iter().sum::<u32>());
    assert_eq!(read_waitcnt(&machine), slow_waitcnt);
}

fn assert_arm_waitcnt_write_slows_control_transfer_fetches_in_region(
    fast_waitcnt: u16,
    slow_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) {
    let slow_control_transfer_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region(
        fast_waitcnt,
        slow_waitcnt,
        region,
    ));
    let fast_control_transfer_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region(
        fast_waitcnt,
        fast_waitcnt,
        region,
    ));
    let slow_straight_line_cycle_counts =
        execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine_for_region(fast_waitcnt, slow_waitcnt, region));
    let fast_straight_line_cycle_counts =
        execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine_for_region(fast_waitcnt, fast_waitcnt, region));
    let machine = execute_machine_instructions(
        build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region(fast_waitcnt, slow_waitcnt, region),
        2,
    );
    let expected_branch_cycle_delta = (slow_straight_line_cycle_counts[2] - fast_straight_line_cycle_counts[2])
        + (expected_arm_control_transfer_refill_cycle_count(slow_waitcnt, region) - expected_arm_control_transfer_refill_cycle_count(fast_waitcnt, region));

    assert_eq!(slow_control_transfer_cycle_counts[0], fast_control_transfer_cycle_counts[0]);
    assert_eq!(
        slow_control_transfer_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(fast_waitcnt, slow_waitcnt, region)
    );
    assert_eq!(
        fast_control_transfer_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(fast_waitcnt, fast_waitcnt, region)
    );
    assert_eq!(
        slow_control_transfer_cycle_counts[2] - fast_control_transfer_cycle_counts[2],
        expected_branch_cycle_delta
    );
    assert!(slow_control_transfer_cycle_counts[2] > fast_control_transfer_cycle_counts[2]);
    assert_eq!(
        slow_control_transfer_cycle_counts[3],
        expected_arm_sequential_fetch_cycle_count(slow_waitcnt, region)
    );
    assert_eq!(
        fast_control_transfer_cycle_counts[3],
        expected_arm_sequential_fetch_cycle_count(fast_waitcnt, region)
    );
    assert!(slow_control_transfer_cycle_counts[3] > fast_control_transfer_cycle_counts[3]);
    assert_eq!(read_waitcnt(&machine), slow_waitcnt);
}

fn assert_thumb_waitcnt_write_slows_control_transfer_fetches_in_region(
    fast_waitcnt: u16,
    slow_waitcnt: u16,
    region: WaitcntTestGamePakRegion,
) {
    let slow_control_transfer_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(
        fast_waitcnt,
        slow_waitcnt,
        region,
    ));
    let fast_control_transfer_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(
        fast_waitcnt,
        fast_waitcnt,
        region,
    ));
    let slow_straight_line_cycle_counts =
        execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine_for_region(fast_waitcnt, slow_waitcnt, region));
    let fast_straight_line_cycle_counts =
        execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine_for_region(fast_waitcnt, fast_waitcnt, region));
    let machine = execute_machine_instructions(
        build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(fast_waitcnt, slow_waitcnt, region),
        2,
    );
    let expected_branch_cycle_delta = (slow_straight_line_cycle_counts[2] - fast_straight_line_cycle_counts[2])
        + (expected_thumb_control_transfer_refill_cycle_count(slow_waitcnt, region) - expected_thumb_control_transfer_refill_cycle_count(fast_waitcnt, region));

    assert_eq!(slow_control_transfer_cycle_counts[0], fast_control_transfer_cycle_counts[0]);
    assert_eq!(
        slow_control_transfer_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(fast_waitcnt, slow_waitcnt, region)
    );
    assert_eq!(
        fast_control_transfer_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(fast_waitcnt, fast_waitcnt, region)
    );
    assert_eq!(
        slow_control_transfer_cycle_counts[2] - fast_control_transfer_cycle_counts[2],
        expected_branch_cycle_delta
    );
    assert!(slow_control_transfer_cycle_counts[2] > fast_control_transfer_cycle_counts[2]);
    assert_eq!(
        slow_control_transfer_cycle_counts[3],
        expected_thumb_sequential_fetch_cycle_count(slow_waitcnt, region)
    );
    assert_eq!(
        fast_control_transfer_cycle_counts[3],
        expected_thumb_sequential_fetch_cycle_count(fast_waitcnt, region)
    );
    assert!(slow_control_transfer_cycle_counts[3] > fast_control_transfer_cycle_counts[3]);
    assert_eq!(read_waitcnt(&machine), slow_waitcnt);
}

fn assert_arm_waitcnt_write_enabling_prefetch_banks_immediate_rom_fetch_credit_in_region(region: WaitcntTestGamePakRegion) {
    let disabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_DISABLE_VALUE,
        region,
    ));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ));
    let machine = execute_machine_instructions(
        build_arm_waitcnt_prefetch_write_test_machine_for_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region),
        2,
    );
    let expected_disabled_fetch_cycle_count = expected_arm_sequential_fetch_cycle_count(WAITCNT_DISABLE_VALUE, region);
    let expected_enabled_first_fetch_cycle_count = expected_arm_single_prefetched_fetch_cycle_count(WAITCNT_PREFETCH_ENABLED_VALUE, region);

    assert_eq!(enabled_cycle_counts[0], disabled_cycle_counts[0]);
    assert_eq!(
        enabled_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region)
    );
    assert_eq!(
        disabled_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(WAITCNT_DISABLE_VALUE, WAITCNT_DISABLE_VALUE, region)
    );
    assert_eq!(disabled_cycle_counts[2], expected_disabled_fetch_cycle_count);
    assert_eq!(disabled_cycle_counts[3], expected_disabled_fetch_cycle_count);
    assert_eq!(enabled_cycle_counts[2], expected_enabled_first_fetch_cycle_count);
    assert_eq!(enabled_cycle_counts[3], expected_disabled_fetch_cycle_count);
    assert!(enabled_cycle_counts[2] < disabled_cycle_counts[2]);
    assert!(enabled_cycle_counts[2..].iter().sum::<u32>() < disabled_cycle_counts[2..].iter().sum::<u32>());
    assert_eq!(read_waitcnt(&machine), WAITCNT_PREFETCH_ENABLED_VALUE);
}

fn assert_arm_waitcnt_write_enabling_prefetch_accelerates_only_immediate_control_transfer_fetch_in_region(region: WaitcntTestGamePakRegion) {
    let disabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_DISABLE_VALUE,
        region,
    ));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ));
    let machine = execute_machine_instructions(
        build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region),
        2,
    );
    let expected_disabled_branch_fetch_cycle_count = expected_arm_sequential_fetch_cycle_count(WAITCNT_DISABLE_VALUE, region);
    let expected_enabled_branch_fetch_cycle_count = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ))[2];

    assert_eq!(enabled_cycle_counts[0], disabled_cycle_counts[0]);
    assert_eq!(
        enabled_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region)
    );
    assert_eq!(
        disabled_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(WAITCNT_DISABLE_VALUE, WAITCNT_DISABLE_VALUE, region)
    );
    assert_eq!(
        disabled_cycle_counts[2] - enabled_cycle_counts[2],
        expected_disabled_branch_fetch_cycle_count - expected_enabled_branch_fetch_cycle_count
    );
    assert!(enabled_cycle_counts[2] < disabled_cycle_counts[2]);
    assert_eq!(read_waitcnt(&machine), WAITCNT_PREFETCH_ENABLED_VALUE);
}

fn assert_thumb_waitcnt_write_enabling_prefetch_banks_immediate_rom_fetch_credit_in_region(region: WaitcntTestGamePakRegion) {
    let disabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_DISABLE_VALUE,
        region,
    ));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ));
    let machine = execute_machine_instructions(
        build_thumb_waitcnt_prefetch_write_test_machine_for_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region),
        2,
    );
    let expected_disabled_fetch_cycle_count = expected_thumb_sequential_fetch_cycle_count(WAITCNT_DISABLE_VALUE, region);

    assert_eq!(enabled_cycle_counts[0], disabled_cycle_counts[0]);
    assert_eq!(
        enabled_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region)
    );
    assert_eq!(
        disabled_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(WAITCNT_DISABLE_VALUE, WAITCNT_DISABLE_VALUE, region)
    );
    assert_eq!(disabled_cycle_counts[2], expected_disabled_fetch_cycle_count);
    assert_eq!(disabled_cycle_counts[3], expected_disabled_fetch_cycle_count);
    assert_eq!(enabled_cycle_counts[2], 1);
    assert_eq!(enabled_cycle_counts[3], expected_disabled_fetch_cycle_count);
    assert!(enabled_cycle_counts[2] < disabled_cycle_counts[2]);
    assert!(enabled_cycle_counts[2..].iter().sum::<u32>() < disabled_cycle_counts[2..].iter().sum::<u32>());
    assert_eq!(read_waitcnt(&machine), WAITCNT_PREFETCH_ENABLED_VALUE);
}

fn assert_thumb_waitcnt_write_enabling_prefetch_accelerates_only_immediate_control_transfer_fetch_in_region(region: WaitcntTestGamePakRegion) {
    let disabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_DISABLE_VALUE,
        region,
    ));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ));
    let machine = execute_machine_instructions(
        build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region),
        2,
    );
    let expected_disabled_branch_fetch_cycle_count = expected_thumb_sequential_fetch_cycle_count(WAITCNT_DISABLE_VALUE, region);
    let expected_enabled_branch_fetch_cycle_count = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_DISABLE_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ))[2];

    assert_eq!(enabled_cycle_counts[0], disabled_cycle_counts[0]);
    assert_eq!(
        enabled_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(WAITCNT_DISABLE_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region)
    );
    assert_eq!(
        disabled_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(WAITCNT_DISABLE_VALUE, WAITCNT_DISABLE_VALUE, region)
    );
    assert_eq!(
        disabled_cycle_counts[2] - enabled_cycle_counts[2],
        expected_disabled_branch_fetch_cycle_count - expected_enabled_branch_fetch_cycle_count
    );
    assert!(enabled_cycle_counts[2] < disabled_cycle_counts[2]);
    assert_eq!(read_waitcnt(&machine), WAITCNT_PREFETCH_ENABLED_VALUE);
}

fn assert_arm_waitcnt_write_disabling_prefetch_discards_banked_rom_fetch_credit_in_region(region: WaitcntTestGamePakRegion) {
    let disable_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        region,
    ));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ));
    let machine = execute_machine_instructions(
        build_arm_waitcnt_prefetch_write_test_machine_for_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, region),
        2,
    );
    let expected_disable_fetch_cycle_count = expected_arm_sequential_fetch_cycle_count(WAITCNT_DISABLE_VALUE, region);

    assert_eq!(disable_cycle_counts[0], enabled_cycle_counts[0]);
    assert_eq!(
        disable_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, region)
    );
    assert_eq!(
        enabled_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region)
    );
    assert_eq!(disable_cycle_counts[2], expected_disable_fetch_cycle_count);
    assert_eq!(disable_cycle_counts[3], expected_disable_fetch_cycle_count);
    assert!(disable_cycle_counts[2] > enabled_cycle_counts[2]);
    assert!(disable_cycle_counts[2..].iter().sum::<u32>() > enabled_cycle_counts[2..].iter().sum::<u32>());
    assert_eq!(read_waitcnt(&machine), WAITCNT_DISABLE_VALUE);
}

fn assert_arm_waitcnt_write_disabling_prefetch_prevents_immediate_control_transfer_fetch_acceleration_in_region(region: WaitcntTestGamePakRegion) {
    let disable_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        region,
    ));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ));
    let machine = execute_machine_instructions(
        build_arm_waitcnt_prefetch_control_transfer_test_machine_for_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, region),
        2,
    );
    let expected_disable_branch_fetch_cycle_count = expected_arm_sequential_fetch_cycle_count(WAITCNT_DISABLE_VALUE, region);
    let expected_enabled_branch_fetch_cycle_count = execute_instruction_cycle_counts::<4>(build_arm_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ))[2];

    assert_eq!(disable_cycle_counts[0], enabled_cycle_counts[0]);
    assert_eq!(
        disable_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, region)
    );
    assert_eq!(
        enabled_cycle_counts[1],
        expected_arm_waitcnt_write_instruction_cycle_count(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region)
    );
    assert_eq!(
        disable_cycle_counts[2] - enabled_cycle_counts[2],
        expected_disable_branch_fetch_cycle_count - expected_enabled_branch_fetch_cycle_count
    );
    assert!(disable_cycle_counts[2] > enabled_cycle_counts[2]);
    assert_eq!(read_waitcnt(&machine), WAITCNT_DISABLE_VALUE);
}

fn assert_thumb_waitcnt_write_disabling_prefetch_discards_banked_rom_fetch_credit_in_region(region: WaitcntTestGamePakRegion) {
    let disable_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        region,
    ));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ));
    let machine = execute_machine_instructions(
        build_thumb_waitcnt_prefetch_write_test_machine_for_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, region),
        2,
    );
    let expected_disable_fetch_cycle_count = expected_thumb_sequential_fetch_cycle_count(WAITCNT_DISABLE_VALUE, region);

    assert_eq!(disable_cycle_counts[0], enabled_cycle_counts[0]);
    assert_eq!(
        disable_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, region)
    );
    assert_eq!(
        enabled_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region)
    );
    assert_eq!(disable_cycle_counts[2], expected_disable_fetch_cycle_count);
    assert_eq!(disable_cycle_counts[3], expected_disable_fetch_cycle_count);
    assert!(disable_cycle_counts[2] > enabled_cycle_counts[2]);
    assert!(disable_cycle_counts[3] > enabled_cycle_counts[3]);
    assert_eq!(read_waitcnt(&machine), WAITCNT_DISABLE_VALUE);
}

fn assert_thumb_waitcnt_write_disabling_prefetch_prevents_immediate_control_transfer_fetch_acceleration_in_region(region: WaitcntTestGamePakRegion) {
    let disable_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_DISABLE_VALUE,
        region,
    ));
    let enabled_cycle_counts = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ));
    let machine = execute_machine_instructions(
        build_thumb_waitcnt_prefetch_control_transfer_test_machine_for_region(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, region),
        2,
    );
    let expected_disable_branch_fetch_cycle_count = expected_thumb_sequential_fetch_cycle_count(WAITCNT_DISABLE_VALUE, region);
    let expected_enabled_branch_fetch_cycle_count = execute_instruction_cycle_counts::<4>(build_thumb_waitcnt_prefetch_write_test_machine_for_region(
        WAITCNT_PREFETCH_ENABLED_VALUE,
        WAITCNT_PREFETCH_ENABLED_VALUE,
        region,
    ))[2];

    assert_eq!(disable_cycle_counts[0], enabled_cycle_counts[0]);
    assert_eq!(
        disable_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_DISABLE_VALUE, region)
    );
    assert_eq!(
        enabled_cycle_counts[1],
        expected_thumb_waitcnt_write_instruction_cycle_count(WAITCNT_PREFETCH_ENABLED_VALUE, WAITCNT_PREFETCH_ENABLED_VALUE, region)
    );
    assert_eq!(
        disable_cycle_counts[2] - enabled_cycle_counts[2],
        expected_disable_branch_fetch_cycle_count - expected_enabled_branch_fetch_cycle_count
    );
    assert!(disable_cycle_counts[2] > enabled_cycle_counts[2]);
    assert_eq!(read_waitcnt(&machine), WAITCNT_DISABLE_VALUE);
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
    if GbaWaitstateControl::new(initial_waitcnt).game_pak_prefetch_enabled() {
        if arm_execution {
            1
        } else {
            expected_thumb_single_prefetched_fetch_cycle_count()
        }
    } else if arm_execution {
        expected_arm_sequential_fetch_cycle_count(initial_waitcnt, region)
    } else {
        expected_thumb_sequential_fetch_cycle_count(initial_waitcnt, region)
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
