use emulation_arm_core::ArmExecutionMode;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Arm7tdmiPreprovedMemoryTailDirectSafeRun {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    direct_safe_memory_plan_run_op_count: u16,
}

impl Arm7tdmiPreprovedMemoryTailDirectSafeRun {
    const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        direct_safe_memory_plan_run_op_count: u16,
    ) -> Self {
        Self {
            instruction_address,
            execution_mode,
            direct_safe_memory_plan_run_op_count,
        }
    }

    pub(super) const fn key(self) -> (u8, u32) {
        preproved_memory_tail_direct_safe_run_key(self.execution_mode, self.instruction_address)
    }
}

#[derive(Debug, Default)]
pub(super) struct Arm7tdmiPreprovedMemoryTailDirectSafeRunTable {
    runs: Vec<Arm7tdmiPreprovedMemoryTailDirectSafeRun>,
}

impl Arm7tdmiPreprovedMemoryTailDirectSafeRunTable {
    pub(super) fn clear(&mut self) {
        self.runs.clear();
    }

    pub(super) fn record(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        direct_safe_memory_plan_run_op_count: u16,
    ) {
        if direct_safe_memory_plan_run_op_count == 0 {
            return;
        }
        let key = preproved_memory_tail_direct_safe_run_key(execution_mode, instruction_address);
        match self.runs.binary_search_by(|run| run.key().cmp(&key)) {
            Ok(run_index) => {
                self.runs[run_index].direct_safe_memory_plan_run_op_count = self.runs[run_index]
                    .direct_safe_memory_plan_run_op_count
                    .max(direct_safe_memory_plan_run_op_count);
            }
            Err(run_index) => self.runs.insert(
                run_index,
                Arm7tdmiPreprovedMemoryTailDirectSafeRun::new(instruction_address, execution_mode, direct_safe_memory_plan_run_op_count),
            ),
        }
    }

    pub(super) fn direct_safe_run_op_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u16 {
        let key = preproved_memory_tail_direct_safe_run_key(execution_mode, instruction_address);
        self.runs
            .binary_search_by(|run| run.key().cmp(&key))
            .ok()
            .map(|run_index| self.runs[run_index].direct_safe_memory_plan_run_op_count)
            .unwrap_or_default()
    }
}

const fn preproved_memory_tail_direct_safe_run_key(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> (u8, u32) {
    preproved_run_key(execution_mode, instruction_address)
}

const fn preproved_run_key(
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> (u8, u32) {
    let execution_mode_key = match execution_mode {
        ArmExecutionMode::Arm => 0,
        ArmExecutionMode::Thumb => 1,
    };
    (execution_mode_key, instruction_address)
}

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

pub(super) fn mark_preproved_runtime_safe_run_op_counts(
    preproved_runtime_safe_run_op_counts: &mut [u16],
    runtime_safe_active_tail_op_counts: &[u16],
    block_op_index: usize,
    max_effect_op_count: u16,
) -> Option<u16> {
    if max_effect_op_count == 0 {
        return None;
    }
    preproved_runtime_safe_run_op_counts.get(block_op_index)?;
    runtime_safe_active_tail_op_counts.get(block_op_index)?;
    let preproved_effect_op_count = usize::from(max_effect_op_count).min(
        preproved_runtime_safe_run_op_counts
            .len()
            .checked_sub(block_op_index)?,
    );
    let run_end_index = block_op_index.checked_add(preproved_effect_op_count)?;
    for op_index in block_op_index..run_end_index {
        let runtime_safe_op_count = *runtime_safe_active_tail_op_counts.get(op_index)?;
        if runtime_safe_op_count == 0 {
            continue;
        }
        let remaining_preproved_effect_op_count = u16::try_from(run_end_index.checked_sub(op_index)?).ok()?;
        let preproved_runtime_safe_run_op_count = preproved_runtime_safe_run_op_counts.get_mut(op_index)?;
        *preproved_runtime_safe_run_op_count = (*preproved_runtime_safe_run_op_count).max(runtime_safe_op_count.min(remaining_preproved_effect_op_count));
    }

    Some(max_effect_op_count)
}
