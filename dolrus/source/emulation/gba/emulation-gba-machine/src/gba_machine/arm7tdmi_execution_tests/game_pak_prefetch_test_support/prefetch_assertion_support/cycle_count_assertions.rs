use super::super::super::super::GbaMachine;
use super::super::super::execution_test_support::execute_instruction_cycle_counts;

pub(in super::super::super) fn assert_prefetch_cycle_counts<const STEP_COUNT: usize>(
    build_machine: fn(u16) -> GbaMachine,
    baseline_waitcnt: u16,
    prefetched_waitcnt: u16,
    expected_baseline_cycle_counts: [u32; STEP_COUNT],
    expected_prefetched_cycle_counts: [u32; STEP_COUNT],
) {
    let baseline_cycle_counts = execute_instruction_cycle_counts::<STEP_COUNT>(build_machine(baseline_waitcnt));
    let prefetched_cycle_counts = execute_instruction_cycle_counts::<STEP_COUNT>(build_machine(prefetched_waitcnt));

    assert_eq!(baseline_cycle_counts, expected_baseline_cycle_counts);
    assert_eq!(prefetched_cycle_counts, expected_prefetched_cycle_counts);
}
