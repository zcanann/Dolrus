pub(super) fn mark_preproved_memory_tail_direct_safe_run_op_counts(
    preproved_memory_tail_direct_safe_run_op_counts: &mut [u16],
    block_op_index: usize,
    direct_safe_memory_plan_run_op_count: u16,
) -> Option<u16> {
    preproved_memory_tail_direct_safe_run_op_counts.get(block_op_index)?;
    let run_op_count = usize::from(direct_safe_memory_plan_run_op_count);
    let run_end_index = block_op_index.checked_add(run_op_count)?;
    if run_end_index > preproved_memory_tail_direct_safe_run_op_counts.len() {
        return None;
    }

    for (op_offset, preproved_memory_tail_direct_safe_run_op_count) in preproved_memory_tail_direct_safe_run_op_counts[block_op_index..run_end_index]
        .iter_mut()
        .enumerate()
    {
        *preproved_memory_tail_direct_safe_run_op_count = direct_safe_memory_plan_run_op_count.saturating_sub(u16::try_from(op_offset).ok()?);
    }

    Some(direct_safe_memory_plan_run_op_count)
}
