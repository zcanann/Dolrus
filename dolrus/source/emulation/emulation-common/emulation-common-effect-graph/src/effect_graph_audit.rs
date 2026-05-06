#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphAuditSummary {
    instruction_count: usize,
    block_count: usize,
    routine_candidate_count: usize,
    call_like_edge_count: usize,
    return_like_terminal_count: usize,
    indirect_or_unknown_exit_count: usize,
    back_edge_count: usize,
    loop_candidate_count: usize,
    unknown_instruction_count: usize,
    system_instruction_count: usize,
    register_only_instruction_count: usize,
    memory_read_instruction_count: usize,
    memory_write_instruction_count: usize,
    block_memory_instruction_count: usize,
    block_memory_read_instruction_count: usize,
    block_memory_write_instruction_count: usize,
    memory_effect_block_count: usize,
    straight_line_optimizable_block_count: usize,
    routine_optimizable_candidate_count: usize,
}

impl EffectGraphAuditSummary {
    pub(crate) fn set_instruction_count(
        &mut self,
        instruction_count: usize,
    ) {
        self.instruction_count = instruction_count;
    }

    pub(crate) fn set_block_count(
        &mut self,
        block_count: usize,
    ) {
        self.block_count = block_count;
    }

    pub(crate) fn set_routine_candidate_count(
        &mut self,
        routine_candidate_count: usize,
    ) {
        self.routine_candidate_count = routine_candidate_count;
    }

    pub(crate) fn set_loop_candidate_count(
        &mut self,
        loop_candidate_count: usize,
    ) {
        self.loop_candidate_count = loop_candidate_count;
    }

    pub(crate) fn increment_call_like_edge_count(&mut self) {
        self.call_like_edge_count = self.call_like_edge_count.saturating_add(1);
    }

    pub(crate) fn increment_return_like_terminal_count(&mut self) {
        self.return_like_terminal_count = self.return_like_terminal_count.saturating_add(1);
    }

    pub(crate) fn increment_indirect_or_unknown_exit_count(&mut self) {
        self.indirect_or_unknown_exit_count = self.indirect_or_unknown_exit_count.saturating_add(1);
    }

    pub(crate) fn increment_back_edge_count(&mut self) {
        self.back_edge_count = self.back_edge_count.saturating_add(1);
    }

    pub(crate) fn increment_unknown_instruction_count(&mut self) {
        self.unknown_instruction_count = self.unknown_instruction_count.saturating_add(1);
    }

    pub(crate) fn increment_system_instruction_count(&mut self) {
        self.system_instruction_count = self.system_instruction_count.saturating_add(1);
    }

    pub(crate) fn increment_register_only_instruction_count(&mut self) {
        self.register_only_instruction_count = self.register_only_instruction_count.saturating_add(1);
    }

    pub(crate) fn increment_memory_read_instruction_count(&mut self) {
        self.memory_read_instruction_count = self.memory_read_instruction_count.saturating_add(1);
    }

    pub(crate) fn increment_memory_write_instruction_count(&mut self) {
        self.memory_write_instruction_count = self.memory_write_instruction_count.saturating_add(1);
    }

    pub(crate) fn increment_block_memory_instruction_count(&mut self) {
        self.block_memory_instruction_count = self.block_memory_instruction_count.saturating_add(1);
    }

    pub(crate) fn increment_block_memory_read_instruction_count(&mut self) {
        self.block_memory_read_instruction_count = self.block_memory_read_instruction_count.saturating_add(1);
    }

    pub(crate) fn increment_block_memory_write_instruction_count(&mut self) {
        self.block_memory_write_instruction_count = self.block_memory_write_instruction_count.saturating_add(1);
    }

    pub(crate) fn increment_memory_effect_block_count(&mut self) {
        self.memory_effect_block_count = self.memory_effect_block_count.saturating_add(1);
    }

    pub(crate) fn increment_straight_line_optimizable_block_count(&mut self) {
        self.straight_line_optimizable_block_count = self.straight_line_optimizable_block_count.saturating_add(1);
    }

    pub(crate) fn increment_routine_optimizable_candidate_count(&mut self) {
        self.routine_optimizable_candidate_count = self.routine_optimizable_candidate_count.saturating_add(1);
    }

    pub const fn instruction_count(&self) -> usize {
        self.instruction_count
    }

    pub const fn block_count(&self) -> usize {
        self.block_count
    }

    pub const fn routine_candidate_count(&self) -> usize {
        self.routine_candidate_count
    }

    pub const fn call_like_edge_count(&self) -> usize {
        self.call_like_edge_count
    }

    pub const fn return_like_terminal_count(&self) -> usize {
        self.return_like_terminal_count
    }

    pub const fn indirect_or_unknown_exit_count(&self) -> usize {
        self.indirect_or_unknown_exit_count
    }

    pub const fn back_edge_count(&self) -> usize {
        self.back_edge_count
    }

    pub const fn loop_candidate_count(&self) -> usize {
        self.loop_candidate_count
    }

    pub const fn unknown_instruction_count(&self) -> usize {
        self.unknown_instruction_count
    }

    pub const fn system_instruction_count(&self) -> usize {
        self.system_instruction_count
    }

    pub const fn register_only_instruction_count(&self) -> usize {
        self.register_only_instruction_count
    }

    pub const fn memory_read_instruction_count(&self) -> usize {
        self.memory_read_instruction_count
    }

    pub const fn memory_write_instruction_count(&self) -> usize {
        self.memory_write_instruction_count
    }

    pub const fn block_memory_instruction_count(&self) -> usize {
        self.block_memory_instruction_count
    }

    pub const fn block_memory_read_instruction_count(&self) -> usize {
        self.block_memory_read_instruction_count
    }

    pub const fn block_memory_write_instruction_count(&self) -> usize {
        self.block_memory_write_instruction_count
    }

    pub const fn memory_effect_block_count(&self) -> usize {
        self.memory_effect_block_count
    }

    pub const fn straight_line_optimizable_block_count(&self) -> usize {
        self.straight_line_optimizable_block_count
    }

    pub const fn routine_optimizable_candidate_count(&self) -> usize {
        self.routine_optimizable_candidate_count
    }
}
